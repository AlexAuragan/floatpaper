//! Explorer desktop attachment. WorkerW is an undocumented shell convention;
//! fail closed if Explorer does not expose a separate background host.
use anyhow::{bail, Context, Result};
use std::{ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{GetLastError, SetLastError, BOOL, HWND, LPARAM, POINT, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW, ScreenToClient},
    UI::WindowsAndMessaging::*,
};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    Legacy,
    Nested,
}

struct Search {
    worker: HWND,
    icon_host: HWND,
    layout: Layout,
}

// On newer Explorer versions the icon view and wallpaper WorkerW are
// siblings under Progman. FindWindowEx starts *after* the icon view, so
// we only select a WorkerW behind the icons in sibling Z order.
unsafe fn nested_worker(progman: HWND) -> Option<Search> {
    let view = FindWindowExW(progman, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
    if view.is_null() { return None; }
    let worker = FindWindowExW(progman, view, wide("WorkerW").as_ptr(), null());
    if worker.is_null() || !FindWindowExW(worker, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
        return None;
    }
    Some(Search { worker, icon_host: progman, layout: Layout::Nested })
}
unsafe extern "system" fn find_worker(hwnd: HWND, param: LPARAM) -> BOOL {
    let search = &mut *(param as *mut Search);
    let view = FindWindowExW(hwnd, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
    if view.is_null() { return 1; }
    // Traditional Explorer layout: a separate WorkerW follows the window
    // containing the desktop icons in top-level Z order.
    let worker = FindWindowExW(null_mut(), hwnd, wide("WorkerW").as_ptr(), null());
    if !worker.is_null() && FindWindowExW(worker, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
        search.worker = worker;
        search.icon_host = hwnd;
        return 0;
    }
    1
}

fn discover(progman: HWND) -> Option<Search> {
    // Prefer the specific modern layout over unrelated top-level WorkerWs.
    if let Some(found) = unsafe { nested_worker(progman) } { return Some(found); }
    let mut search = Search { worker: null_mut(), icon_host: null_mut(), layout: Layout::Legacy };
    unsafe { EnumWindows(Some(find_worker), &mut search as *mut Search as LPARAM); }
    if search.worker.is_null() { None } else { Some(search) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub name: String,
    pub primary: bool,
    pub bounds: (i32, i32, i32, i32),
    pub work_area: (i32, i32, i32, i32),
}

pub fn monitors() -> Result<Vec<Monitor>> {
    struct State {
        monitors: Vec<Monitor>,
        error: Option<std::io::Error>,
    }
    unsafe extern "system" fn visit(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let state = &mut *(data as *mut State);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
            state.error = Some(std::io::Error::last_os_error());
            return 0;
        }
        let end = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
        let rect = info.monitorInfo.rcMonitor;
        let work = info.monitorInfo.rcWork;
        state.monitors.push(Monitor {
            name: String::from_utf16_lossy(&info.szDevice[..end]),
            primary: info.monitorInfo.dwFlags & 1 != 0,
            bounds: (rect.left, rect.top, rect.right, rect.bottom),
            work_area: (work.left, work.top, work.right, work.bottom),
        });
        1
    }
    let mut state = State { monitors: Vec::new(), error: None };
    let ok = unsafe { EnumDisplayMonitors(null_mut(), null(), Some(visit), &mut state as *mut State as LPARAM) };
    if let Some(error) = state.error { return Err(error).context("Get monitor information"); }
    if ok == 0 { return Err(std::io::Error::last_os_error()).context("Enumerate displays"); }
    state.monitors.sort_by(|a,b| b.primary.cmp(&a.primary).then_with(|| a.name.cmp(&b.name)));
    Ok(state.monitors)
}

pub fn selected(monitors: &[Monitor], output: Option<&str>) -> Vec<Monitor> {
    monitors.iter().filter(|m| match output {
        None => true,
        Some(s) if s.eq_ignore_ascii_case("all") => true,
        Some(s) if s.eq_ignore_ascii_case("primary") => m.primary,
        Some(s) => m.name.eq_ignore_ascii_case(s) ||
            m.name.rsplit('\\').next().is_some_and(|name| name.eq_ignore_ascii_case(s)),
    }).cloned().collect()
}

pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
pub struct Host {
    worker: HWND,
    icon_host: HWND,
    pid: u32,
    layout: Layout,
}
impl Host {
    pub fn find() -> Result<Self> {
        unsafe {
            let progman = FindWindowW(wide("Progman").as_ptr(), null());
            if progman.is_null() { bail!("Explorer desktop window (Progman) not found"); }
            // Ask Explorer to expose its background WorkerW. Never hide, move
            // or destroy Explorer's own windows.
            let mut result = 0usize;
            if discover(progman).is_none() {
                if SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_ABORTIFHUNG, 1000, &mut result) == 0 {
                    eprintln!("Explorer WorkerW request: {}", std::io::Error::last_os_error());
                }
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            let found = loop {
                if let Some(found) = discover(progman) { break found; }
                if Instant::now() >= deadline {
                    bail!("Explorer did not expose a background WorkerW behind the desktop icons (checked nested Progman and legacy top-level layouts)");
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let mut pid = 0;
            let mut icon_pid = 0;
            let mut shell_pid = 0;
            GetWindowThreadProcessId(found.worker, &mut pid);
            GetWindowThreadProcessId(found.icon_host, &mut icon_pid);
            GetWindowThreadProcessId(progman, &mut shell_pid);
            if pid == 0 || pid != shell_pid || pid != icon_pid {
                bail!("Desktop background and icon host do not belong to the same Explorer process");
            }
            eprintln!("Explorer desktop WorkerW attached ({:?} layout, PID {pid})", found.layout);
            Ok(Self { worker: found.worker, icon_host: found.icon_host, pid, layout: found.layout })
        }
    }
    pub fn hwnd(&self) -> HWND {
        match self.layout {
            Layout::Legacy => self.worker,
            Layout::Nested => self.icon_host,
        }
    }
    pub fn layered(&self) -> bool { self.layout == Layout::Nested }

    // Modern Explorer uses a nonredirected Progman and layered children.
    // Our own window must be a sibling between DefView and WorkerW.
    pub fn attach(&self, window: HWND, rect: &Placement) -> Result<()> {
        if self.layered() {
            unsafe {
                // Configure opacity while still a top-level layered HWND.
                if SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                    return Err(std::io::Error::last_os_error()).context("Set opaque layered wallpaper");
                }
                let style = GetWindowLongW(window, GWL_STYLE) as u32;
                SetLastError(0);
                let old = SetWindowLongW(window, GWL_STYLE, ((style & !WS_POPUP) | WS_CHILD) as i32);
                let error = GetLastError();
                if old == 0 && error != 0 {
                    bail!("Set wallpaper child style failed (Win32 error {error})");
                }
                SetLastError(0);
                let previous = SetParent(window, self.hwnd());
                let error = GetLastError();
                if previous.is_null() && error != 0 {
                    bail!("SetParent(Progman) failed (Win32 error {error})");
                }
                if GetParent(window) != self.hwnd() {
                    bail!("SetParent(Progman) did not attach wallpaper (Win32 error {error})");
                }
                eprintln!("Layered wallpaper created and reparented to Progman");
            }
        }
        self.verify(window)?;
        self.place(window, rect)?;
        eprintln!("Wallpaper window positioned ({:?}, {}x{}, layered={})",
            self.layout, rect.width, rect.height, self.layered());
        Ok(())
    }
    pub fn verify(&self, window: HWND) -> Result<()> {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(self.worker, &mut pid);
            if IsWindow(self.worker) == 0 || IsWindow(self.icon_host) == 0 ||
                IsWindow(window) == 0 || GetParent(window) != self.hwnd() || pid != self.pid {
                bail!("Explorer desktop host changed; restart Floatpaper live");
            }
            let view = FindWindowExW(self.icon_host, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
            if view.is_null() ||
                !FindWindowExW(self.worker, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
                bail!("Explorer desktop icon layout changed; stopping wallpaper");
            }
            let expected = match self.layout {
                Layout::Nested => FindWindowExW(self.icon_host, view, wide("WorkerW").as_ptr(), null()),
                Layout::Legacy => FindWindowExW(null_mut(), self.icon_host, wide("WorkerW").as_ptr(), null()),
            };
            if expected != self.worker || (self.layout == Layout::Nested && GetParent(self.worker) != self.icon_host) {
                bail!("Explorer background WorkerW order changed; stopping wallpaper");
            }
        }
        Ok(())
    }
    pub fn monitor_rect(&self, monitor: &Monitor) -> Result<Placement> {
        let (left, top, right, bottom) = monitor.bounds;
        let mut origin = POINT { x: left, y: top };
        if unsafe { ScreenToClient(self.hwnd(), &mut origin) } == 0 {
            return Err(std::io::Error::last_os_error()).context("Map monitor to desktop client coordinates");
        }
        Ok(Placement { x: origin.x, y: origin.y,
            width: u32::try_from(right - left).context("Invalid monitor width")?,
            height: u32::try_from(bottom - top).context("Invalid monitor height")? })
    }
    pub fn place(&self, window: HWND, rect: &Placement) -> Result<()> {
        self.verify(window)?;
        unsafe {
            let mut current: RECT = std::mem::zeroed();
            if GetWindowRect(window, &mut current) == 0 {
                return Err(std::io::Error::last_os_error()).context("Get wallpaper bounds");
            }
            let mut origin = POINT { x: current.left, y: current.top };
            if ScreenToClient(self.hwnd(), &mut origin) == 0 {
                return Err(std::io::Error::last_os_error()).context("Map wallpaper bounds");
            }
            let (after, order_flags, needs_order) = if self.layered() {
                let view = FindWindowExW(self.icon_host, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
                if view.is_null() { bail!("Desktop icon view disappeared"); }
                {
                    let mut sibling = GetWindow(view, GW_HWNDNEXT);
                    let mut in_band = false;
                    while !sibling.is_null() && sibling != self.worker {
                        if sibling == window { in_band = true; break; }
                        sibling = GetWindow(sibling, GW_HWNDNEXT);
                    }
                    (view, 0, !in_band)
                }
            } else {
                (null_mut(), SWP_NOZORDER, false)
            };
            if needs_order || origin.x != rect.x || origin.y != rect.y ||
                current.right - current.left != rect.width as i32 ||
                current.bottom - current.top != rect.height as i32 {
                if SetWindowPos(window, after, rect.x, rect.y, rect.width as i32, rect.height as i32,
                    order_flags | SWP_NOACTIVATE) == 0 {
                    return Err(std::io::Error::last_os_error()).context("Position desktop wallpaper");
                }
            }
        }
        Ok(())
    }
}
