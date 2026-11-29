//! Windows native local-file wallpaper playback via Media Foundation Media Engine.
//! Reuse the existing Explorer host, HWND ownership, monitor and visibility
//! policies. No external player, shell, GPU frame readback or video audio.
use super::{control::Server, desktop::{self, Window}, visibility, wallpaper::{self, Host, Monitor}};
use crate::control::Clock;
use anyhow::{bail, Context, Result};
use std::{
    ffi::c_void, path::Path, ptr::null_mut,
    sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}, mpsc},
    thread, time::{Duration, Instant},
};
use windows::{
    core::{BSTR, ComInterface, GUID, HRESULT, Interface, IUnknown, IUnknown_Vtbl},
    Win32::{
        Foundation::{RECT, E_NOINTERFACE, E_POINTER, S_OK},
        Media::MediaFoundation::*,
        System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
    },
};
use windows_sys::Win32::{System::Threading::SetEvent, UI::WindowsAndMessaging::*};

struct Platform;
impl Platform {
    fn new() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.context("Initialize video COM apartment")?;
        // MF_VERSION is the SDK version 2 plus API version 0x70.
        if let Err(e) = unsafe { MFStartup(0x0002_0070, 0) } {
            unsafe { CoUninitialize(); }
            return Err(e).context("Start Media Foundation (install Media Feature Pack on Windows N)");
        }
        Ok(Self)
    }
}
impl Drop for Platform {
    fn drop(&mut self) {
        if let Err(e) = unsafe { MFShutdown() } { eprintln!("Shutdown Media Foundation: {e}"); }
        unsafe { CoUninitialize(); }
    }
}

// A small native COM callback, using the already locked windows crate without
// pulling in its optional proc macros. The callback never touches a player or
// HWND; only copied event data crosses from MF threads to the owner thread.
#[derive(Clone, Copy)]
enum Event {
    Ready,
    FormatChanged,
    Error { code: usize, detail: u32 },
}
#[repr(C)]
struct Notify {
    vtable: *const IMFMediaEngineNotify_Vtbl,
    references: AtomicU32,
    events: mpsc::Sender<Event>,
}
unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if out.is_null() { return E_POINTER; }
    *out = null_mut();
    if iid.is_null() { return E_POINTER; }
    if *iid == IUnknown::IID || *iid == IMFMediaEngineNotify::IID {
        add_ref(this);
        *out = this;
        S_OK
    } else { E_NOINTERFACE }
}
unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    (*(this.cast::<Notify>())).references.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let ptr = this.cast::<Notify>();
    let count = (*ptr).references.fetch_sub(1, Ordering::Release) - 1;
    if count == 0 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(ptr));
    }
    count
}
unsafe extern "system" fn notify(this: *mut c_void, event: u32, param1: usize, param2: u32) -> HRESULT {
    if event == MF_MEDIA_ENGINE_EVENT_NOTIFYSTABLESTATE.0 as u32 {
        // Required handshake if the engine supplies a stable-state event.
        if SetEvent(param1 as *mut c_void) == 0 {
            return HRESULT::from_win32(windows_sys::Win32::Foundation::GetLastError());
        }
        return S_OK;
    }
    let event = if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
        Event::Error { code: param1, detail: param2 }
    } else if event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32 {
        Event::Ready
    } else if event == MF_MEDIA_ENGINE_EVENT_FORMATCHANGE.0 as u32 {
        Event::FormatChanged
    } else { return S_OK; };
    // The receiver may already be dropped during normal shutdown.
    let _ = (*(this.cast::<Notify>())).events.send(event);
    S_OK
}
static NOTIFY_VTABLE: IMFMediaEngineNotify_Vtbl = IMFMediaEngineNotify_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query, AddRef: add_ref, Release: release },
    EventNotify: notify,
};
fn callback(events: mpsc::Sender<Event>) -> IMFMediaEngineNotify {
    let ptr = Box::into_raw(Box::new(Notify {
        vtable: &NOTIFY_VTABLE, references: AtomicU32::new(1), events,
    }));
    // The initial COM reference is transferred to the windows wrapper.
    unsafe { IMFMediaEngineNotify::from_raw(ptr.cast()) }
}

// Convert a canonical Windows filename into a file URL. Percent-encoding
// keeps spaces, #, %, and non-ASCII filenames from changing URL semantics.
fn file_url(path: &Path) -> Result<String> {
    let path = path.to_str().context("Video path must be UTF-8")?;
    let (prefix, tail) = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        ("file://", unc)
    } else if let Some(drive) = path.strip_prefix(r"\\?\") {
        ("file:///", drive)
    } else if let Some(unc) = path.strip_prefix(r"\\") {
        ("file://", unc)
    } else {
        ("file:///", path)
    };
    if prefix == "file:///" && !(tail.as_bytes().get(1) == Some(&b':') && tail.as_bytes().get(2) == Some(&b'\\')) {
        bail!("Video requires a local drive path or UNC file path");
    }
    let mut url = prefix.to_owned();
    for (index, byte) in tail.bytes().enumerate() {
        match byte {
            b'\\' | b'/' => url.push('/'),
            b':' if prefix == "file:///" && index == 1 => url.push(':'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => url.push(byte as char),
            _ => {
                use std::fmt::Write;
                write!(&mut url, "%{byte:02X}")?;
            }
        }
    }
    Ok(url)
}

fn cover(video: (u32, u32), output: (u32, u32)) -> MFVideoNormalizedRect {
    let aspect = video.0 as f32 / video.1 as f32;
    let target = output.0 as f32 / output.1 as f32;
    let (x, y) = if aspect > target {
        ((1.0 - target / aspect) * 0.5, 0.0)
    } else {
        (0.0, (1.0 - aspect / target) * 0.5)
    };
    MFVideoNormalizedRect { left: x, top: y, right: 1.0 - x, bottom: 1.0 - y }
}

struct Player(IMFMediaEngine);
impl Drop for Player {
    fn drop(&mut self) {
        if let Err(e) = unsafe { self.0.Shutdown() } {
            eprintln!("Shutdown video player: {e}");
        }
    }
}

// Player drops before its HWND. There is one independent native decoder
// and playback position per selected monitor.
struct Screen {
    player: Player,
    events: mpsc::Receiver<Event>,
    window: Window,
    monitor: Monitor,
    ready: bool,
    opened: Instant,
    playing: bool,
    suspended: bool,
    size: (u32, u32),
    layout_dirty: bool,
}
impl Screen {
    fn new(host: &Host, monitor: Monitor, source: &BSTR, factory: &IMFMediaEngineClassFactory) -> Result<Self> {
        let window = desktop::desktop_window(host, &monitor)?;
        let (tx, events) = mpsc::channel();
        let callback = callback(tx);
        let mut attributes = None;
        unsafe { MFCreateAttributes(&mut attributes, 2) }.context("Create video attributes")?;
        let attributes = attributes.context("Missing video attributes")?;
        unsafe {
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)?;
            attributes.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, window.0 as usize as u64)?;
        }
        let player = Player(unsafe { factory.CreateInstance(0, &attributes) }.context("Create native video player")?);
        unsafe {
            player.0.SetMuted(true)?;
            player.0.SetLoop(true)?;
            player.0.SetAutoPlay(false)?;
            player.0.SetSource(source).context("Open video source")?;
        }
        Ok(Self { player, events, window, monitor, ready: false, opened: Instant::now(),
            playing: false, suspended: false, size: (0, 0), layout_dirty: true })
    }

    fn tick(&mut self, manual_pause: bool) -> Result<()> {
        for event in self.events.try_iter() {
            match event {
                Event::Ready if !self.ready => {
                    if !unsafe { self.player.0.HasVideo() }.as_bool() {
                        bail!("File does not contain a video stream");
                    }
                    self.ready = true;
                    self.layout_dirty = true;
                    eprintln!("Output {}: video ready", self.monitor.name);
                }
                Event::FormatChanged => self.layout_dirty = true,
                Event::Error { code, detail } => bail!("Media Foundation playback error on {} (code {code}, HRESULT {detail:#010x})", self.monitor.name),
                Event::Ready => {}
            }
        }
        if !self.ready {
            if self.opened.elapsed() >= Duration::from_secs(30) {
                bail!("Timed out opening video on {}", self.monitor.name);
            }
            return Ok(());
        }
        let size = desktop::client_size(self.window.0)?;
        if size != self.size {
            self.size = size;
            self.layout_dirty = true;
        }
        let active = !manual_pause && !self.suspended && size.0 > 0 && size.1 > 0;
        if active != self.playing {
            unsafe {
                if active {
                    self.player.0.Play().context("Resume native video")?;
                    self.layout_dirty = true;
                } else {
                    self.player.0.Pause().context("Pause native video")?;
                }
            }
            self.playing = active;
        }
        if self.layout_dirty && size.0 > 0 && size.1 > 0 && !self.suspended {
            let mut width = 0;
            let mut height = 0;
            unsafe { self.player.0.GetVideoAspectRatio(Some(&mut width), Some(&mut height)) }
                .context("Read video display aspect ratio")?;
            if width == 0 || height == 0 {
                unsafe { self.player.0.GetNativeVideoSize(Some(&mut width), Some(&mut height)) }
                    .context("Read video size")?;
            }
            if width == 0 || height == 0 { bail!("Video has invalid dimensions"); }
            let source = cover((width, height), size);
            let destination = RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 };
            let extended: IMFMediaEngineEx = self.player.0.cast().context("Get video layout controls")?;
            unsafe { extended.UpdateVideoStream(Some(&source), Some(&destination), None) }
                .context("Size native wallpaper video")?;
            self.layout_dirty = false;
        }
        Ok(())
    }
}

pub fn run(path: &Path, output: &str, hwdec: &str) -> Result<()> {
    // The Windows Media Engine chooses its decoder; mpv-specific names do
    // not select Media Foundation transforms. Reject rather than ignore them.
    if !matches!(hwdec, "auto" | "auto-safe") {
        bail!("Windows native video supports --hwdec auto or auto-safe (Media Foundation selects the decoder)");
    }
    let path = path.canonicalize().context("Video path does not exist")?;
    if !path.is_file() { bail!("Video path must be a regular file"); }
    let url = BSTR::from(file_url(&path)?.as_str());
    desktop::initialize_windows()?;
    let _platform = Platform::new()?;
    let factory: IMFMediaEngineClassFactory = unsafe {
        CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)
    }.context("Create Media Foundation video factory")?;
    let mut server = Server::bind()?;
    let host = Host::find()?;
    let monitors = wallpaper::monitors()?;
    for monitor in &monitors {
        eprintln!("Available output: {}{}", monitor.name, if monitor.primary { " (primary)" } else { "" });
    }
    let selected = wallpaper::selected(&monitors, Some(output));
    if selected.is_empty() { bail!("No connected output matches {output:?}"); }
    let mut screens = selected.into_iter().map(|m| Screen::new(&host, m, &url, &factory)).collect::<Result<Vec<_>>>()?;
    let running = Arc::new(AtomicBool::new(true));
    let stop = running.clone();
    ctrlc::set_handler(move || stop.store(false, Ordering::Release)).context("Install video Ctrl-C handler")?;
    let mut clock = Clock::new(Instant::now());
    let mut check_host = Instant::now();
    let mut check_visibility = Instant::now();
    let mut visibility_error = false;
    let enabled = std::env::var_os("FLOATPAPER_DISABLE_FULLSCREEN_PAUSE").is_none();
    let maximize = std::env::var_os("FLOATPAPER_SUSPEND_ON_MAXIMIZE").as_deref() != Some(std::ffi::OsStr::new("0"));
    eprintln!("Windows native video: muted, looping, automatic decoder selection; press Ctrl-C to stop");
    while running.load(Ordering::Acquire) {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if msg.message == WM_QUIT { return Ok(()); }
            unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
        }
        let now = Instant::now();
        server.poll(|command| {
                if command == crate::control::Command::Stop { return "stopping"; }
            let was_paused = clock.paused();
            clock.apply(command, Instant::now());
            if was_paused != clock.paused() { eprintln!("Video wallpaper {}", clock.status()); }
            clock.status()
        })?;
        if server.stopped() { break; }
        if now >= check_host {
            check_host = now + Duration::from_secs(1);
            let selected = wallpaper::selected(&wallpaper::monitors()?, Some(output));
            screens.retain(|s| selected.iter().any(|m| m.name == s.monitor.name));
            for monitor in selected {
                if let Some(screen) = screens.iter_mut().find(|s| s.monitor.name == monitor.name) {
                    host.verify(screen.window.0)?;
                    host.place(screen.window.0, &host.monitor_rect(&monitor)?)?;
                    screen.monitor = monitor;
                } else {
                    screens.push(Screen::new(&host, monitor, &url, &factory)?);
                    check_visibility = now;
                }
            }
        }
        if enabled && now >= check_visibility {
            check_visibility = now + Duration::from_millis(250);
            let candidates = match visibility::candidate_windows() {
                Ok(windows) => { visibility_error = false; windows }
                Err(e) => {
                    if !visibility_error {
                        eprintln!("Video visibility detection failed: {e:#}; playing all outputs");
                        visibility_error = true;
                    }
                    Vec::new()
                }
            };
            for screen in &mut screens {
                let reason = visibility::reason(&candidates, screen.monitor.bounds, screen.monitor.work_area, maximize);
                if screen.suspended != reason.is_some() {
                    screen.suspended = reason.is_some();
                    if let Some(reason) = reason {
                        eprintln!("Output {}: suspended ({})", screen.monitor.name, reason.label());
                    } else {
                        eprintln!("Output {}: visible", screen.monitor.name);
                        screen.layout_dirty = true;
                    }
                }
            }
        }
        for screen in &mut screens { screen.tick(clock.paused())?; }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_urls_escape_special_characters_and_keep_unc() {
        assert_eq!(file_url(Path::new(r"\\?\C:\My Videos\#100%.mp4")).unwrap(), "file:///C:/My%20Videos/%23100%25.mp4");
        assert_eq!(file_url(Path::new(r"\\?\UNC\server\share\clip.mp4")).unwrap(), "file://server/share/clip.mp4");
        assert_eq!(file_url(Path::new(r"C:\vidéo.mp4")).unwrap(), "file:///C:/vid%C3%A9o.mp4");
    }
    #[test]
    fn cover_preserves_aspect_ratio() {
        let r = cover((1920, 1080), (1000, 1000));
        assert!((r.left - 0.21875).abs() < 0.0001);
        assert_eq!(r.top, 0.0);
        let r = cover((1080, 1920), (1920, 1080));
        assert!(r.top > 0.3 && r.left == 0.0);
        let r = cover((1920, 1080), (1280, 720));
        assert_eq!((r.left, r.top, r.right, r.bottom), (0.0, 0.0, 1.0, 1.0));
    }
}
