//! One cancellable worker per named command, shared by all render groups.
use crate::scene::{Scene, TextSource};
use anyhow::{Context, Result};
use crate::platform::process::execute;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub type Values = BTreeMap<String, String>;

pub struct Commands {
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    values: Arc<Mutex<Values>>,
    workers: Vec<JoinHandle<()>>,
}
impl Commands {
    pub fn new(scene: &Scene, base: &Path, allowed: bool) -> Result<Self> {
        let mut this = Self {
            active: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
            values: Arc::new(Mutex::new(BTreeMap::new())),
            workers: Vec::new(),
        };
        if !allowed {
            return Ok(this);
        }
        for (name, source) in &scene.text_sources {
            let TextSource::Command {
                command,
                interval,
                timeout,
                ..
            } = source
            else {
                continue;
            };
            if scene.day_clock.as_deref() != Some(name.as_str())
                && !scene.layers.iter().any(|l| {
                    l.shapes
                        .iter()
                        .any(|s| s.text_source.as_deref() == Some(name.as_str()))
                })
            {
                continue;
            }
            let name = name.clone();
            let command = command.clone();
            let interval = Duration::from_secs_f64(*interval);
            let timeout = Duration::from_secs_f64(*timeout);
            let base = base.to_path_buf();
            let active = this.active.clone();
            let stop = this.stop.clone();
            let generation = this.generation.clone();
            let values = this.values.clone();
            this.workers.push(
                thread::Builder::new()
                    .name("floatpaper-text".into())
                    .spawn(move || {
                        let mut due = Instant::now();
                        let mut last_error = None;
                        let mut observed = generation.load(Ordering::Acquire);
                        while !stop.load(Ordering::Acquire) {
                            let epoch = generation.load(Ordering::Acquire);
                            if epoch != observed {
                                observed = epoch;
                                due = Instant::now();
                            }
                            if !active.load(Ordering::Acquire) {
                                due = Instant::now();
                                thread::park();
                                continue;
                            }
                            if Instant::now() < due {
                                thread::park_timeout(due.saturating_duration_since(Instant::now()));
                                continue;
                            }
                            let start = Instant::now();
                            let result = execute(&command, &base, timeout, || {
                                !active.load(Ordering::Acquire)
                                    || stop.load(Ordering::Acquire)
                                    || generation.load(Ordering::Acquire) != epoch
                            });
                            let mut map = values.lock().expect("command values mutex poisoned");
                            if !active.load(Ordering::Acquire)
                                || stop.load(Ordering::Acquire)
                                || generation.load(Ordering::Acquire) != epoch
                            {
                                map.remove(&name);
                            } else {
                                match result {
                                    Ok(value) => {
                                        map.insert(name.clone(), value);
                                        last_error = None;
                                    }
                                    Err(e) => {
                                        map.remove(&name);
                                        let message = format!("{e:#}");
                                        if last_error.as_ref() != Some(&message) {
                                            eprintln!(
                                                "Text command {name}: {message}; using default"
                                            );
                                        }
                                        last_error = Some(message);
                                    }
                                }
                            }
                            drop(map);
                            // At most one child per source; missed intervals are not queued.
                            due = (start + interval).max(Instant::now());
                        }
                    })
                    .context("Start text command worker")?,
            );
        }
        Ok(this)
    }
    pub fn set_active(&self, active: bool) {
        let previous = self.active.swap(active, Ordering::AcqRel);
        if previous != active {
            self.generation.fetch_add(1, Ordering::AcqRel);
        }
        if previous && !active {
            self.values
                .lock()
                .expect("command values mutex poisoned")
                .clear();
        }
        if previous != active {
            for worker in &self.workers {
                worker.thread().unpark();
            }
        }
    }
    pub fn snapshot(&self) -> Values {
        self.values
            .lock()
            .expect("command values mutex poisoned")
            .clone()
    }
}
impl Drop for Commands {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.active.store(false, Ordering::Release);
        for worker in &self.workers {
            worker.thread().unpark();
        }
        for worker in self.workers.drain(..) {
            if worker.join().is_err() {
                eprintln!("Text command worker panicked");
            }
        }
    }
}

