#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use std::{fs, io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::mpsc, thread, time::Duration};

struct Family {
    name: String,
    variants: Vec<PathBuf>,
    preview: PathBuf,
}

fn discover(root: &Path) -> std::io::Result<Vec<Family>> {
    let mut families = Vec::new();
    for entry in fs::read_dir(root.join("scenes"))? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() { continue; }
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut variants = Vec::new();
        for child in fs::read_dir(entry.path())? {
            let child = child?;
            let p = child.path();
            if !child.file_type()?.is_file() || p.extension().and_then(|s| s.to_str()) != Some("toml") { continue; }
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if (cfg!(windows) && stem.ends_with("_reactive") && entry.path().join(format!("{stem}_windows.toml")).is_file())
                || (!cfg!(windows) && stem.ends_with("_windows")) { continue; }
            variants.push(p);
        }
        variants.sort();
        if !variants.is_empty() {
            families.push(Family { name, variants, preview: entry.path().join("preview.png") });
        }
    }
    families.sort_by(|a,b| a.name.cmp(&b.name));
    Ok(families)
}

fn locate() -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bin = if cfg!(windows) { "floatpaper.exe" } else { "floatpaper" };
    let parent = exe.parent().ok_or("GUI executable has no parent")?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let root = parent.ancestors().chain(cwd.ancestors()).find(|p| p.join("scenes").is_dir())
        .ok_or("No scenes directory found. Launch from the complete bundle or repository.")?.to_path_buf();
    let cli = [parent.join(bin), root.join(bin), root.join("target/release").join(bin)]
        .into_iter().find(|p| p.is_file()).ok_or("Build floatpaper or place it next to the GUI.")?;
    Ok((root, cli))
}

struct Job {
    kind: &'static str,
    child: Child,
}

struct App {
    root: PathBuf,
    cli: PathBuf,
    families: Vec<Family>,
    family: usize,
    variant: usize,
    texture: Option<egui::TextureHandle>,
    preview_error: String,
    status: String,
    log: String,
    tx: mpsc::SyncSender<String>,
    rx: mpsc::Receiver<String>,
    jobs: Vec<Job>,
    width: u32,
    height: u32,
    fps: u32,
    duration: String,
    output: String,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::sync_channel(256);
        let mut app = Self { root: PathBuf::new(), cli: PathBuf::new(), families: vec![], family: 0, variant: 0,
            texture: None, preview_error: String::new(), status: String::new(), log: String::new(), tx, rx,
            jobs: vec![], width: 3840, height: 2160, fps: 30, duration: String::new(), output: String::new() };
        match locate().and_then(|(root, cli)| {
            let families = discover(&root).map_err(|e| format!("Discover scenes: {e}"))?;
            Ok((root, cli, families))
        }) {
            Ok((root, cli, families)) => { app.root = root; app.cli = cli; app.families = families; app.select(ctx, 0); }
            Err(e) => app.status = e,
        }
        app
    }

    fn select(&mut self, ctx: &egui::Context, index: usize) {
        self.family = index;
        self.texture = None;
        self.preview_error.clear();
        if let Some(family) = self.families.get(index) {
            self.variant = family.variants.iter().position(|p| p.file_stem().and_then(|s| s.to_str()) == Some(family.name.as_str())).unwrap_or(0);
            match image::open(&family.preview) {
                Ok(img) => {
                    let img = img.to_rgba8();
                    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    self.texture = Some(ctx.load_texture(&family.name, color, egui::TextureOptions::LINEAR));
                }
                Err(e) => self.preview_error = format!("Preview unavailable: {e}"),
            }
        }
    }

    fn start(&mut self, kind: &'static str, args: Vec<std::ffi::OsString>) {
        let mut command = Command::new(&self.cli);
        command.args(args).current_dir(&self.root).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        match command.spawn() {
            Ok(mut child) => {
                fn read(stream: impl std::io::Read + Send + 'static, tx: mpsc::SyncSender<String>) {
                    thread::spawn(move || {
                        for line in BufReader::new(stream).lines() {
                            let line = match line { Ok(s) => s, Err(e) => format!("Read process output: {e}") };
                            // Keep draining even if the GUI closes or the log queue fills.
                            let _ = tx.try_send(line);
                        }
                    });
                }
                if let Some(out) = child.stdout.take() { read(out, self.tx.clone()); }
                if let Some(err) = child.stderr.take() { read(err, self.tx.clone()); }
                self.jobs.push(Job { kind, child });
                self.status = format!("Started {kind}");
            }
            Err(e) => self.status = format!("Cannot start {kind}: {e}"),
        }
    }

    fn poll(&mut self) {
        for line in self.rx.try_iter() {
            self.log.push_str(&line);
            self.log.push('\n');
            if self.log.len() > 32768 {
                let mut cut = self.log.len() - 32768;
                while !self.log.is_char_boundary(cut) { cut += 1; }
                self.log.drain(..cut);
            }
        }
        let mut i = 0;
        while i < self.jobs.len() {
            match self.jobs[i].child.try_wait() {
                Ok(Some(code)) => {
                    let job = self.jobs.remove(i);
                    self.status = format!("{} exited: {}", job.kind, code);
                }
                Ok(None) => i += 1,
                Err(e) => { self.status = format!("Process status: {e}"); i += 1; }
            }
        }
    }

    fn export(&mut self, scene: &Path, video: bool) {
        let ext = if video { "mp4" } else { "png" };
        let name = scene.file_stem().and_then(|s| s.to_str()).unwrap_or("wallpaper");
        let Some(path) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("{name}.{ext}")).save_file() else { return; };
        let mut args = vec![if video { "export" } else { "screenshot" }.into(), scene.as_os_str().to_owned(), "-o".into(), path.into_os_string(),
            "--width".into(), self.width.to_string().into(), "--height".into(), self.height.to_string().into()];
        if video {
            args.extend(["--fps".into(), self.fps.to_string().into()]);
            if !self.duration.trim().is_empty() {
                args.extend(["--duration".into(), self.duration.trim().into()]);
            }
        }
        self.start(if video { "MP4 export" } else { "PNG export" }, args);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        if !self.jobs.is_empty() { ctx.request_repaint_after(Duration::from_millis(150)); }
        egui::SidePanel::left("families").default_width(200.0).show(ctx, |ui| {
            ui.heading("Wallpapers");
            egui::ScrollArea::vertical().show(ui, |ui| {
                for i in 0..self.families.len() {
                    if ui.selectable_label(i == self.family, self.families[i].name.replace('_', " ")).clicked() { self.select(ctx, i); }
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if let Some(family) = self.families.get(self.family) {
                    ui.heading(family.name.replace('_', " "));
                    if let Some(texture) = &self.texture {
                        ui.add(egui::Image::new(texture).max_width(ui.available_width().min(800.0)));
                    } else { ui.label(&self.preview_error); }
                    egui::ComboBox::from_label("Variant").selected_text(family.variants[self.variant].file_stem().unwrap_or_default().to_string_lossy())
                        .show_ui(ui, |ui| {
                            for (i, p) in family.variants.iter().enumerate() {
                                ui.selectable_value(&mut self.variant, i, p.file_stem().unwrap_or_default().to_string_lossy());
                            }
                        });
                    let scene = family.variants[self.variant].clone();
                    let static_png = self.root.join("wallpapers").join(format!("{}.png", family.name));
                    ui.horizontal(|ui| { ui.label("Output (blank = all)"); ui.text_edit_singleline(&mut self.output); });
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.jobs.iter().any(|j| j.kind == "live"), egui::Button::new("Set live wallpaper")).clicked() {
                            let mut args = vec!["live".into(), scene.as_os_str().to_owned()];
                            if !self.output.trim().is_empty() { args.extend(["--output".into(), self.output.trim().into()]); }
                            self.start("live", args);
                        }
                        if ui.button("Preview").clicked() { self.start("preview", vec!["preview".into(), scene.as_os_str().to_owned()]); }
                        if ui.button("Pause / resume").clicked() { self.start("toggle", vec!["toggle".into()]); }
                        if ui.button("Stop GUI-started live").clicked() {
                            if let Some(job) = self.jobs.iter_mut().find(|j| j.kind == "live") {
                                self.status = match job.child.kill() { Ok(()) => "Stop requested".into(), Err(e) => format!("Stop failed: {e}") };
                            }
                        }
                    });
                    ui.separator();
                    ui.heading("Export");
                    ui.horizontal(|ui| {
                        ui.label("Width"); ui.add(egui::DragValue::new(&mut self.width).range(1..=8192));
                        ui.label("Height"); ui.add(egui::DragValue::new(&mut self.height).range(1..=8192));
                        ui.label("FPS"); ui.add(egui::DragValue::new(&mut self.fps).range(1..=240));
                    });
                    ui.horizontal(|ui| { ui.label("MP4 duration (blank = full loop)"); ui.text_edit_singleline(&mut self.duration); });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Export PNG").clicked() { self.export(&scene, false); }
                        if ui.button("Export MP4").clicked() { self.export(&scene, true); }
                        if ui.add_enabled(static_png.is_file(), egui::Button::new("Save bundled 4K PNG")).clicked() {
                            if let Some(dest) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(static_png.file_name().unwrap_or_default().to_string_lossy().as_ref()).save_file() {
                                self.status = match fs::OpenOptions::new().write(true).create_new(true).open(&dest).and_then(|mut out| std::io::copy(&mut fs::File::open(&static_png)?, &mut out)) {
                                    Ok(_) => format!("Saved {}", dest.display()), Err(e) => format!("Save failed: {e}"),
                                };
                            }
                        }
                    });
                    ui.label("Offline exports use default command text and no live audio. Commands are never trusted automatically.");
                }
                ui.separator();
                ui.label(&self.status);
                egui::CollapsingHeader::new("Process log").default_open(true).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut self.log).interactive(false).desired_rows(8).desired_width(f32::INFINITY));
                });
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native("Floatpaper", eframe::NativeOptions::default(), Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}
