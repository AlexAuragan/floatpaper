//! Native Win32 preview; rendering and scene interpretation stay in the shared engine.
pub use crate::platform::Mode;
use crate::{audio::{Frame, LiveAudio}, renderer::{Gpu, Renderer}, scene::Scene};
use anyhow::{bail, Context, Result};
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
        WM_DESTROY => { PostQuitMessage(0); 0 }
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

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0); }
    }
}

fn client_size(hwnd: HWND) -> Result<(u32, u32)> {
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Get preview client size");
    }
    Ok(((rect.right - rect.left).max(0) as u32, (rect.bottom - rect.top).max(0) as u32))
}

fn create_window(width: u32, height: u32, parent: HWND, x: i32, y: i32, layered: bool) -> Result<Window> {
    let w = i32::try_from(width).context("Preview width too large")?;
    let h = i32::try_from(height).context("Preview height too large")?;
    unsafe {
        // Failure can mean DPI awareness was already set by the process.
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            eprintln!("Set per-monitor DPI awareness: {}", std::io::Error::last_os_error());
        }
        let module = GetModuleHandleW(null());
        if module.is_null() { return Err(std::io::Error::last_os_error()).context("Get module handle"); }
        let class = wide("FloatpaperPreview");
        let title = wide("Floatpaper preview");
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

fn render_window(path: &Path, mode: Mode) -> Result<()> {
    let path = path.canonicalize().context("Scene path does not exist")?;
    let base = path.parent().context("Missing scene directory")?;
    let mut scene = Scene::load(&path)?;
    if scene.has_commands() { eprintln!("Windows preview: command sources use configured defaults"); }
    let (window, desktop_host) = match mode {
        Mode::Preview { width, height } => (create_window(width, height, null_mut(), 0, 0, false)?, None),
        Mode::Live { output } => {
            if let Some(output) = output.as_deref() {
                if !output.eq_ignore_ascii_case("primary") {
                    bail!("Windows live currently supports only the primary monitor (--output primary)");
                }
            }
            let host = super::wallpaper::Host::find()?;
            let rect = host.primary_rect()?;
            let window = create_window(rect.width, rect.height, host.hwnd(), rect.x, rect.y, host.layered())?;
            host.attach(window.0, &rect)?;
            unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE); }
            (window, Some(host))
        }
    };
    let running = Arc::new(AtomicBool::new(true));
    let stop = running.clone();
    ctrlc::set_handler(move || stop.store(false, Ordering::Release)).context("Install Ctrl-C handler")?;
    if desktop_host.is_some() {
        eprintln!("Windows live wallpaper: primary monitor; press Ctrl-C to stop");
    }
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
    // The Window guard outlives surface (reverse declaration order).
    let handle = Win32WindowHandle::new(NonZeroIsize::new(window.0 as isize).context("Null HWND")?);
    let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
        raw_window_handle: RawWindowHandle::Win32(handle),
    }) }.context("Create Win32 WGPU surface")?;
    let gpu = Gpu::new(&instance, Some(&surface))?;
    let (width, height) = client_size(window.0)?;
    crate::renderer::check_size(&gpu, width, height)?;
    let mut config = surface.get_default_config(&gpu.adapter, width, height).context("No compatible surface configuration")?;
    let caps = surface.get_capabilities(&gpu.adapter);
    config.format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(config.format);
    config.present_mode = wgpu::PresentMode::Fifo;
    surface.configure(&gpu.device, &config);
    let mut dpi = unsafe { GetDpiForWindow(window.0) };
    let mut renderer = build_renderer(&gpu, &scene, base, &config, dpi)?;
    let (mut events, mut watcher) = watch(&path, &scene).context("Watch preview scene")?;
    let mut capture = LiveAudio::new();
    let mut audio = Frame::default();
    let mut responses = scene.audio_responses();
    let mut audio_last = Instant::now();
    let mut start = Instant::now();
    let mut next_frame = start;
    let mut reload_at = None;
    let mut check_host_at = Instant::now();
    while running.load(Ordering::Acquire) {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_QUIT { return Ok(()); }
            unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
        let now = Instant::now();
        if let Some(host) = &desktop_host {
            if now >= check_host_at {
                check_host_at = now + Duration::from_secs(1);
                host.verify(window.0)?;
                host.place(window.0, &host.primary_rect()?)?;
            }
        }
        for event in events.try_iter() {
            match event {
                Ok(event) if matches!(event.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_)) => {
                    reload_at = Some(now + Duration::from_millis(180));
                }
                Ok(_) => {}
                Err(e) => eprintln!("Preview watcher: {e}"),
            }
        }
        let (w, h) = client_size(window.0)?;
        if w == 0 || h == 0 || unsafe { IsIconic(window.0) } != 0 {
            capture.set_active(false, scene.audio.sensitivity);
            audio.advance(capture.snapshot(), &responses, 0.0, false);
            audio_last = Instant::now();
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let new_dpi = unsafe { GetDpiForWindow(window.0) };
        if (w, h) != (config.width, config.height) {
            crate::renderer::check_size(&gpu, w, h)?;
            let mut replacement = config.clone();
            replacement.width = w;
            replacement.height = h;
            let new_renderer = build_renderer(&gpu, &scene, base, &replacement, new_dpi)?;
            surface.configure(&gpu.device, &replacement);
            config = replacement;
            renderer = new_renderer;
            dpi = new_dpi;
        } else if dpi != new_dpi {
            renderer.set_pixel_scale(((new_dpi.max(96) + 48) / 96).max(1));
            dpi = new_dpi;
        }
        if reload_at.is_some_and(|at| now >= at) {
            reload_at = None;
            let result = (|| -> Result<_> {
                let new_scene = Scene::load(&path)?;
                let new_renderer = build_renderer(&gpu, &new_scene, base, &config, dpi)?;
                let new_watch = watch(&path, &new_scene)?;
                Ok((new_scene, new_renderer, new_watch))
            })();
            match result {
                Ok((new_scene, new_renderer, (new_events, new_watcher))) => {
                    capture.set_active(false, scene.audio.sensitivity);
                    scene = new_scene;
                    audio = Frame::default();
                    responses = scene.audio_responses();
                    audio_last = Instant::now();
                    renderer = new_renderer;
                    events = new_events;
                    watcher = new_watcher;
                    start = Instant::now();
                    next_frame = start;
                    eprintln!("Reloaded {}", path.display());
                    if scene.has_commands() { eprintln!("Windows preview: command sources use configured defaults"); }
                }
                Err(e) => eprintln!("Preview reload rejected, keeping previous scene: {e:#}"),
            }
        }
        // Keep the watcher alive even when no filesystem events arrive.
        let _ = &watcher;
        if Instant::now() < next_frame {
            std::thread::sleep(next_frame.saturating_duration_since(Instant::now()).min(Duration::from_millis(5)));
            continue;
        }
        next_frame = Instant::now() + Duration::from_secs_f64(1.0 / f64::from(scene.fps));
        capture.set_active(scene.audio.enabled, scene.audio.sensitivity);
        let audio_now = Instant::now();
        let dt = audio_now.saturating_duration_since(audio_last).as_secs_f64().min(0.1);
        audio_last = audio_now;
        audio.advance(capture.snapshot(), &responses, dt, scene.audio.enabled);
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                surface.configure(&gpu.device, &config);
                continue;
            }
            Err(wgpu::SurfaceError::Timeout) => { eprintln!("Windows preview surface timed out"); continue; }
            Err(wgpu::SurfaceError::OutOfMemory) => bail!("Windows preview GPU out of memory"),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Windows preview") });
        renderer.render(&gpu, &mut encoder, &view, start.elapsed().as_secs_f64(), &audio);
        gpu.queue.submit(Some(encoder.finish()));
        frame.present();
        renderer.profile_submitted();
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
