//! Linux playback monitor capture. The FFT analyzer lives in audio.rs.
use crate::audio::{Analyzer, Signals, BLOCK};
use anyhow::{bail, Context, Result};
use std::{
    io::{ErrorKind, Read},
    os::fd::AsRawFd,
    process::{Child, Command, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, Mutex},
    thread,
    time::{Duration, Instant},
};

struct Capture(Child);
impl Drop for Capture {
    fn drop(&mut self) {
        if let Err(e) = self.0.kill() {
            if e.kind() != ErrorKind::InvalidInput {
                eprintln!("Stop audio capture: {e}");
            }
        }
        if let Err(e) = self.0.wait() {
            eprintln!("Reap audio capture: {e}");
        }
    }
}

pub(crate) fn capture(
    target: Option<&str>,
    sensitivity: f32,
    running: &AtomicBool,
    output: &Mutex<Signals>,
) -> Result<()> {
    // PulseAudio compatibility via PipeWire: an explicit monitor source avoids
    // accidentally capturing the default microphone. No shell or disk recording.
    let target = target.unwrap_or("@DEFAULT_MONITOR@");
    let mut child = Capture(
        Command::new("parec")
            .args([
                "--raw",
                "--format=float32le",
                "--rate=48000",
                "--channels=1",
                "--latency-msec=20",
                "--device",
                target,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .context("Start parec (install libpulse and enable pipewire-pulse)")?,
    );
    let mut pipe = child.0.stdout.take().context("Missing capture stdout")?;
    let fd = pipe.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(std::io::Error::last_os_error()).context("Set nonblocking audio capture");
    }
    let mut analyzer = Analyzer::new(sensitivity);
    let mut bytes = [0u8; BLOCK * 4];
    let mut samples = [0f32; BLOCK];
    let mut used = 0;
    let mut last = Instant::now();
    while running.load(Ordering::Acquire) {
        match pipe.read(&mut bytes[used..]) {
            Ok(0) => bail!("Audio capture closed"),
            Ok(n) => {
                used += n;
                last = Instant::now();
                if used == bytes.len() {
                    for (sample, chunk) in samples.iter_mut().zip(bytes.chunks_exact(4)) {
                        *sample = f32::from_le_bytes(chunk.try_into().expect("four bytes"));
                    }
                    let signals = analyzer.process(&samples);
                    *output.lock().expect("audio mutex poisoned") = signals;
                    used = 0;
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {
                if last.elapsed() > Duration::from_secs(2) && analyzer.filled != 0 {
                    analyzer.reset();
                    *output.lock().expect("audio mutex poisoned") = analyzer.signals;
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e).context("Read audio capture"),
        }
    }
    Ok(())
}

