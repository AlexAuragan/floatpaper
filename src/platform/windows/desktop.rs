//! Native Win32 preview; rendering and scene interpretation stay in the shared engine.
pub use crate::platform::Mode;
use crate::{audio::{Frame, LiveAudio}, renderer::{Gpu, Renderer}, scene::Scene};
use anyhow::{bail, Context, Result};
use super::wallpaper::{self, Host, Monitor};
use crate::control::{Clock, Command};
use notify::{RecursiveMode, Watcher};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, num::NonZeroIsize, path::Path, ptr::{null, null_mut}, sync::mpsc, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{GetLastError, SetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow},
        WindowsAndMessaging::*},
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        // The render loop owns the HWND and drops the surface before destroying it.
        WM_CLOSE => { PostQuitMessage(0); 0 }
        WM_DESTROY => 0,
        WM_ERASEBKGND => 1,
        WM_DPICHANGED => {
            let rect = &*(l as *const RECT);
            SetWindowPos(hwnd, null_mut(), rect.left, rect.top,
                rect.right - rect.left, rect.bottom - rect.top,
                SWP_NOZORDER | SWP_NOACTIVATE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub(super) struct Window(pub(super) HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0); }
    }
}

pub(super) fn client_size(hwnd: HWND) -> Result<(u32, u32)> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Get preview client size");
    }
    Ok(((rect.right - rect.left).max(0) as u32, (rect.bottom - rect.top).max(0) as u32))
}

pub(super) fn initialize_windows() -> Result<()> {
    unsafe {
        // Failure can mean DPI awareness was already set by the process.
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            eprintln!("Set per-monitor DPI awareness: {}", std::io::Error::last_os_error());
        }
        let module = GetModuleHandleW(null());
        if module.is_null() { return Err(std::io::Error::last_os_error()).context("Get module handle"); }
        let class = wide("FloatpaperPreview");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error()).context("Register preview window class");
        }
    }
    Ok(())
}

fn create_window(width: u32, height: u32, parent: HWND, x: i32, y: i32, layered: bool) -> Result<Window> {
    let w = i32::try_from(width).context("Preview width too large")?;
    let h = i32::try_from(height).context("Preview height too large")?;
    unsafe {
        let module = GetModuleHandleW(null());
        if module.is_null() { return Err(std::io::Error::last_os_error()).context("Get module handle"); }
        let class = wide("FloatpaperPreview");
        let title = wide("Floatpaper preview");
        let live = !parent.is_null();
        // Create the modern layered window as a hidden top-level popup first.
        // The child style and Explorer parent are applied in Host::attach.
        let style = if layered { WS_POPUP | WS_CLIPSIBLINGS | WS_CLIPCHILDREN } else if live { WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN } else { WS_OVERLAPPEDWINDOW };
        let mut rect = RECT { left: 0, top: 0, right: w, bottom: h };
        if !live && AdjustWindowRectEx(&mut rect, style, 0, 0) == 0 {
            return Err(std::io::Error::last_os_error()).context("Adjust preview window size");
        }
        let ex_style = if live { WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | if layered { WS_EX_LAYERED | WS_EX_TRANSPARENT } else { 0 } } else { 0 };
        SetLastError(0);
        let hwnd = CreateWindowExW(ex_style, class.as_ptr(), title.as_ptr(), style,
            if live { x } else { CW_USEDEFAULT }, if live { y } else { CW_USEDEFAULT }, rect.right - rect.left, rect.bottom - rect.top,
            if layered { null_mut() } else { parent }, null_mut(), module, null());
        if hwnd.is_null() {
            let error = GetLastError();
            bail!("CreateWindowExW failed (live={live}, layered={layered}, style={style:#x}, ex_style={ex_style:#x}, Win32 error={error})");
        }
        if !live { ShowWindow(hwnd, SW_SHOW); }
        Ok(Window(hwnd))
    }
}

fn watch(path: &Path, scene: &Scene) -> Result<(mpsc::Receiver<notify::Result<notify::Event>>, notify::RecommendedWatcher)> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event| {
        if tx.send(event).is_err() { /* Receiver has closed during shutdown. */ }
    })?;
    let base = path.parent().context("Missing scene directory")?;
    watcher.watch(base, RecursiveMode::Recursive)?;
    let mut dirs = std::collections::BTreeSet::new();
    for relative in scene.effects.iter().chain(scene.layers.iter().flat_map(|l| l.effects.iter())).filter_map(|e| e.shader.as_ref())
        .chain(scene.layers.iter().flat_map(|l| l.shapes.iter()).filter_map(|s| s.path.as_ref())) {
        let full = base.join(relative).canonicalize()?;
        if let Some(dir) = full.parent() {
            if !dir.starts_with(base) { dirs.insert(dir.to_path_buf()); }
        }
    }
    for dir in dirs { watcher.watch(&dir, RecursiveMode::NonRecursive)?; }
    Ok((rx, watcher))
}

fn build_renderer(gpu: &Gpu, scene: &Scene, base: &Path, config: &wgpu::SurfaceConfiguration, dpi: u32) -> Result<Renderer> {
    let mut renderer = Renderer::new(gpu, scene.clone(), base, config.width, config.height, config.format)?;
    // Shared renderer currently uses integer pixel scale (Wayland semantics).
    renderer.set_pixel_scale(((dpi.max(96) + 48) / 96).max(1));
    renderer.enable_profile(gpu, "windows-preview".into());
    Ok(renderer)
}

// Field order is intentional: renderer and surface drop before the HWND.
struct Screen {
    renderer: Renderer,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    dpi: u32,
    window: Window,
    monitor: Option<Monitor>,
    visible: bool,
    fullscreen: bool,
}

fn make_surface(instance: &wgpu::Instance, window: &Window) -> Result<wgpu::Surface<'static>> {
    let handle = Win32WindowHandle::new(NonZeroIsize::new(window.0 as isize).context("Null HWND")?);
    // The caller keeps the Window alive until the surface has been dropped.
    unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
        raw_window_handle: RawWindowHandle::Win32(handle),
    }) }.context("Create Win32 WGPU surface")
}

fn new_screen(gpu: &Gpu, scene: &Scene, base: &Path, window: Window,
    surface: wgpu::Surface<'static>, monitor: Option<Monitor>) -> Result<Screen> {
    let (width, height) = client_size(window.0)?;
    crate::renderer::check_size(gpu, width, height)?;
    let mut config = surface.get_default_config(&gpu.adapter, width, height)
        .context("Selected GPU is incompatible with a monitor surface")?;
    let caps = surface.get_capabilities(&gpu.adapter);
    config.format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(config.format);
    config.present_mode = wgpu::PresentMode::Fifo;
    surface.configure(&gpu.device, &config);
    let dpi = unsafe { GetDpiForWindow(window.0) };
    let renderer = build_renderer(gpu, scene, base, &config, dpi)?;
    Ok(Screen { renderer, surface, config, dpi, window, monitor, visible: true, fullscreen: false })
}

pub(super) fn desktop_window(host: &Host, monitor: &Monitor) -> Result<Window> {
    let rect = host.monitor_rect(monitor)?;
    let window = create_window(rect.width, rect.height, host.hwnd(), rect.x, rect.y, host.layered())?;
    host.attach(window.0, &rect)?;
    unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE); }
    eprintln!("Output {}: {}x{}{}", monitor.name, rect.width, rect.height,
        if monitor.primary { " (primary)" } else { "" });
    Ok(window)
}

fn render_window(path: &Path, mode: Mode) -> Result<()> {
    let path = path.canonicalize().context("Scene path does not exist")?;
    let base = path.parent().context("Missing scene directory")?;
    let mut scene = Scene::load(&path)?;
    let mut commands = crate::text_commands::Commands::new(&scene, base, super::trust::allowed(&path, &scene))?;
    initialize_windows()?;
    let (desktop_host, output, mut windows) = match mode {
        Mode::Preview { width, height } => (None, None,
            vec![(create_window(width, height, null_mut(), 0, 0, false)?, None)]),
        Mode::Live { output } => {
            let host = Host::find()?;
            let available = wallpaper::monitors()?;
            let selected = wallpaper::selected(&available, output.as_deref());
            for monitor in &available {
                eprintln!("Available output: {}{}", monitor.name, if monitor.primary { " (primary)" } else { "" });
            }
            if selected.is_empty() { bail!("No connected output matches {:?}", output); }
            let windows = selected.into_iter().map(|monitor| {
                let window = desktop_window(&host, &monitor)?;
                Ok((window, Some(monitor)))
            }).collect::<Result<Vec<_>>>()?;
            (Some(host), output, windows)
        }
    };
    let running = Arc::new(AtomicBool::new(true));
    let stop = running.clone();
    ctrlc::set_handler(move || stop.store(false, Ordering::Release)).context("Install Ctrl-C handler")?;
    if desktop_host.is_some() { eprintln!("Windows live wallpaper: press Ctrl-C to stop"); }
    // Bind before GPU initialization so a second live instance fails explicitly.
    let mut control = if desktop_host.is_some() {
        Some(super::control::Server::bind()?)
    } else { None };
    // Explicit backend selection for Windows presentation diagnostics.
    // Do not silently fall back when the user requests a specific backend.
    let instance = match std::env::var("WGPU_BACKEND") {
        Ok(value) => {
            let backends = match value.trim().to_ascii_lowercase().as_str() {
                "dx12" => wgpu::Backends::DX12,
                "vulkan" => wgpu::Backends::VULKAN,
                _ => bail!("Unsupported WGPU_BACKEND={value:?}; use dx12 or vulkan on Windows"),
            };
            eprintln!("Requested WGPU backend: {backends:?}");
            wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends,
                ..Default::default()
            })
        }
        Err(std::env::VarError::NotPresent) => {
            // Vulkan can initialize and present without visibly compositing
            // into the raised Explorer desktop's layered child window.
            if desktop_host.as_ref().is_some_and(|host| host.layered()) {
                eprintln!("Windows layered desktop: selecting DirectX 12");
                wgpu::Instance::new(wgpu::InstanceDescriptor {
                    backends: wgpu::Backends::DX12,
                    ..Default::default()
                })
            } else {
                Gpu::instance()
            }
        },
        Err(e) => return Err(e).context("Read WGPU_BACKEND"),
    };
    // Select one GPU using the first surface, then validate all other surfaces.
    let (window, monitor) = windows.remove(0);
    let surface = make_surface(&instance, &window)?;
    let gpu = Gpu::new(&instance, Some(&surface))?;
    let mut screens = vec![new_screen(&gpu, &scene, base, window, surface, monitor)?];
    for (window, monitor) in windows {
        let surface = make_surface(&instance, &window)?;
        screens.push(new_screen(&gpu, &scene, base, window, surface, monitor)?);
    }
    let (mut events, mut watcher) = watch(&path, &scene).context("Watch scene")?;
    let mut capture = LiveAudio::new();
    let mut audio = Frame::default();
    let mut responses = scene.audio_responses();
    let mut audio_last = Instant::now();
    let mut clock = Clock::new(Instant::now());
    let mut next_frame = Instant::now();
    let mut paused_redraw = false;
    let mut reload_at = None;
    let mut check_host_at = Instant::now();
    let mut check_visibility_at = Instant::now();
    let mut visibility_error = false;
    let fullscreen_enabled = desktop_host.is_some() && std::env::var_os("FLOATPAPER_DISABLE_FULLSCREEN_PAUSE").is_none();
    let suspend_on_maximize = std::env::var_os("FLOATPAPER_SUSPEND_ON_MAXIMIZE").as_deref() != Some(std::ffi::OsStr::new("0"));
    if fullscreen_enabled { eprintln!("Windows visibility suspension enabled (fullscreen, maximized={suspend_on_maximize})"); }
    while running.load(Ordering::Acquire) {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_QUIT { return Ok(()); }
            unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
        let now = Instant::now();
        if let Some(server) = &mut control {
            server.poll(|command| {
                if command == crate::control::Command::Stop { return "stopping"; }
                let was_paused = clock.paused();
                clock.apply(command, Instant::now());
                if was_paused != clock.paused() {
                    eprintln!("Wallpaper {}", clock.status());
                    if clock.paused() {
                        commands.set_active(false);
                        capture.set_active(false, scene.audio.sensitivity);
                    } else {
                        audio_last = Instant::now();
                        next_frame = audio_last;
                    }
                }
                clock.status()
            })?;
            if server.stopped() { break; }
        }
        if let Some(host) = &desktop_host {
            if now >= check_host_at {
                check_host_at = now + Duration::from_secs(1);
                let selected = wallpaper::selected(&wallpaper::monitors()?, output.as_deref());
                screens.retain(|screen| screen.monitor.as_ref().is_some_and(|m|
                    selected.iter().any(|current| current.name == m.name)));
                for monitor in selected {
                    if let Some(screen) = screens.iter_mut().find(|s| s.monitor.as_ref().is_some_and(|m| m.name == monitor.name)) {
                        host.verify(screen.window.0)?;
                        host.place(screen.window.0, &host.monitor_rect(&monitor)?)?;
                        screen.monitor = Some(monitor);
                    } else {
                        let window = desktop_window(host, &monitor)?;
                        let surface = make_surface(&instance, &window)?;
                        screens.push(new_screen(&gpu, &scene, base, window, surface, Some(monitor))?);
                        paused_redraw = true;
                    }
                }
            }
        }
        if fullscreen_enabled && now >= check_visibility_at {
            check_visibility_at = now + Duration::from_millis(250);
            // A single desktop snapshot is shared by every monitor.
            let candidates = match super::visibility::candidate_windows() {
                Ok(windows) => { visibility_error = false; windows }
                Err(e) => {
                    if !visibility_error {
                        eprintln!("Fullscreen detection failed: {e:#}; rendering all outputs");
                        visibility_error = true;
                    }
                    Vec::new()
                }
            };
            for screen in &mut screens {
                let Some(monitor) = &screen.monitor else { continue; };
                let reason = super::visibility::reason(&candidates, monitor.bounds, monitor.work_area, suspend_on_maximize);
                let fullscreen = reason.is_some();
                if screen.fullscreen != fullscreen {
                    screen.fullscreen = fullscreen;
                    if let Some(reason) = reason {
                        eprintln!("Output {}: suspended ({})", monitor.name, reason.label());
                    } else {
                        eprintln!("Output {}: visible", monitor.name);
                    }
                    if !fullscreen {
                        paused_redraw = true;
                        next_frame = now;
                    }
                }
            }
        }
        for event in events.try_iter() {
            match event {
                Ok(event) if matches!(event.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_)) => {
                    reload_at = Some(now + Duration::from_millis(180));
                }
                Ok(_) => {}
                Err(e) => eprintln!("Scene watcher: {e}"),
            }
        }
        for screen in &mut screens {
            let (w, h) = client_size(screen.window.0)?;
            screen.visible = w != 0 && h != 0 && unsafe { IsIconic(screen.window.0) } == 0;
            if !screen.visible { continue; }
            let dpi = unsafe { GetDpiForWindow(screen.window.0) };
            if (w, h) != (screen.config.width, screen.config.height) {
                crate::renderer::check_size(&gpu, w, h)?;
                let mut replacement = screen.config.clone();
                replacement.width = w;
                replacement.height = h;
                let renderer = build_renderer(&gpu, &scene, base, &replacement, dpi)?;
                screen.surface.configure(&gpu.device, &replacement);
                screen.config = replacement;
                screen.renderer = renderer;
                paused_redraw = true;
            } else if screen.dpi != dpi {
                screen.renderer.set_pixel_scale(((dpi.max(96) + 48) / 96).max(1));
                paused_redraw = true;
            }
            screen.dpi = dpi;
        }
        if reload_at.is_some_and(|at| now >= at) {
            reload_at = None;
            let result = (|| -> Result<_> {
                let new_scene = Scene::load(&path)?;
                let renderers = screens.iter().map(|s|
                    build_renderer(&gpu, &new_scene, base, &s.config, s.dpi)
                ).collect::<Result<Vec<_>>>()?;
                let new_watch = watch(&path, &new_scene)?;
                let new_commands = crate::text_commands::Commands::new(&new_scene, base, super::trust::allowed(&path, &new_scene))?;
                Ok((new_scene, renderers, new_watch, new_commands))
            })();
            match result {
                Ok((new_scene, renderers, (new_events, new_watcher), new_commands)) => {
                    commands = new_commands;
                    capture.set_active(false, scene.audio.sensitivity);
                    scene = new_scene;
                    audio = Frame::default();
                    responses = scene.audio_responses();
                    audio_last = Instant::now();
                    for (screen, renderer) in screens.iter_mut().zip(renderers) {
                        screen.renderer = renderer;
                    }
                    events = new_events;
                    watcher = new_watcher;
                    let paused = clock.paused();
                    let now = Instant::now();
                    clock = Clock::new(now);
                    if paused { clock.apply(Command::Pause, now); }
                    next_frame = now;
                    paused_redraw = true;
                    eprintln!("Reloaded {}", path.display());
                }
                Err(e) => eprintln!("Scene reload rejected, keeping previous scene: {e:#}"),
            }
        }
        let _ = &watcher;
        let visible = screens.iter().any(|s| s.visible && !s.fullscreen);
        commands.set_active(visible && !clock.paused());
        if !visible {
            capture.set_active(false, scene.audio.sensitivity);
            if !clock.paused() { audio.advance(capture.snapshot(), &responses, 0.0, false); }
            audio_last = Instant::now();
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        if clock.paused() && !paused_redraw {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        if Instant::now() < next_frame {
            std::thread::sleep(next_frame.saturating_duration_since(Instant::now()).min(Duration::from_millis(5)));
            continue;
        }
        next_frame = Instant::now() + Duration::from_secs_f64(1.0 / f64::from(scene.fps));
        capture.set_active(scene.audio.enabled && !clock.paused(), scene.audio.sensitivity);
        let audio_now = Instant::now();
        let dt = audio_now.saturating_duration_since(audio_last).as_secs_f64().min(0.1);
        audio_last = audio_now;
        if !clock.paused() {
            audio.advance(capture.snapshot(), &responses, dt, scene.audio.enabled);
        }
        let t = clock.elapsed(Instant::now()).as_secs_f64();
        paused_redraw = false;
        let command_values = commands.snapshot();
        for screen in screens.iter_mut().filter(|s| s.visible && !s.fullscreen) {
            let frame = match screen.surface.get_current_texture() {
                Ok(frame) => frame,
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                    screen.surface.configure(&gpu.device, &screen.config);
                    paused_redraw = true;
                    continue;
                }
                Err(wgpu::SurfaceError::Timeout) => { eprintln!("Windows surface timed out"); paused_redraw = true; continue; }
                Err(wgpu::SurfaceError::OutOfMemory) => bail!("Windows GPU out of memory"),
            };
            let view = frame.texture.create_view(&Default::default());
            let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Windows render") });
            screen.renderer.set_text_paused(clock.paused());
            if !clock.paused() { screen.renderer.update_command_text(&gpu, &command_values); }
            screen.renderer.render(&gpu, &mut encoder, &view, t, &audio);
            gpu.queue.submit(Some(encoder.finish()));
            frame.present();
            screen.renderer.profile_submitted();
        }
    }
    Ok(())
}

pub fn run(path: &Path, mode: Mode) -> Result<()> {
    match mode {
        Mode::Preview { width, height } => {
            if width == 0 || height == 0 { bail!("Preview dimensions must be positive"); }
            render_window(path, Mode::Preview { width, height })
        }
        Mode::Live { output } => render_window(path, Mode::Live { output }),
    }
}
