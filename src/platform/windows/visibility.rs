//! Conservative fullscreen and maximized-window detection.
//! Borderless fullscreen covers the monitor; a maximized window covers
//! its work area (excluding the taskbar).
use anyhow::{Context, Result};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
    System::Threading::GetCurrentProcessId,
    UI::WindowsAndMessaging::*,
};

pub type Bounds = (i32, i32, i32, i32);

// Allow one pixel of rounding at mixed-DPI boundaries. Use wider arithmetic
// to avoid overflow on virtual desktops with negative coordinates.
pub fn covers(window: Bounds, monitor: Bounds) -> bool {
    let (l,t,r,b) = window;
    let (ml,mt,mr,mb) = monitor;
    r > l && b > t && mr > ml && mb > mt &&
        i64::from(l) <= i64::from(ml) + 1 &&
        i64::from(t) <= i64::from(mt) + 1 &&
        i64::from(r) >= i64::from(mr) - 1 &&
        i64::from(b) >= i64::from(mb) - 1
}

#[derive(Clone, Copy)]
pub struct Candidate {
    bounds: Bounds,
    borderless: bool,
    maximized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Fullscreen,
    Maximized,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fullscreen => "fullscreen",
            Self::Maximized => "maximized",
        }
    }
}

pub fn reason(windows: &[Candidate], monitor: Bounds, work_area: Bounds, suspend_on_maximize: bool) -> Option<Reason> {
    if windows.iter().any(|w| w.borderless && covers(w.bounds, monitor)) {
        Some(Reason::Fullscreen)
    } else if suspend_on_maximize && windows.iter().any(|w| w.maximized && covers(w.bounds, work_area)) {
        Some(Reason::Maximized)
    } else {
        None
    }
}

unsafe fn candidate(hwnd: HWND, own_pid: u32) -> Option<Candidate> {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 { return None; }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == own_pid { return None; }

    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    let borderless = style & WS_CAPTION != WS_CAPTION;
    let maximized = IsZoomed(hwnd) != 0;
    // Keep excluding tool/transparent/layered overlays: geometry alone
    // cannot establish their opacity.
    if style & WS_CHILD != 0 || (!borderless && !maximized) ||
        ex_style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE) != 0 {
        return None;
    }
    if hwnd == GetShellWindow() || hwnd == GetDesktopWindow() { return None; }
    let mut class = [0u16; 128];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    if len <= 0 { return None; }
    let class = String::from_utf16_lossy(&class[..len as usize]);
    if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" |
        "Shell_SecondaryTrayWnd" | "DV2ControlHost" | "Windows.UI.Core.CoreWindow") {
        return None;
    }
    // Cloaked windows include windows on inactive virtual desktops.
    let mut cloaked = 0u32;
    let hr = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(), std::mem::size_of::<u32>() as u32);
    if hr < 0 || cloaked != 0 { return None; }
    let mut rect: RECT = std::mem::zeroed();
    let hr = DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut rect as *mut RECT).cast(), std::mem::size_of::<RECT>() as u32);
    if hr < 0 { return None; }
    Some(Candidate { bounds: (rect.left, rect.top, rect.right, rect.bottom), borderless, maximized })
}

pub fn candidate_windows() -> Result<Vec<Candidate>> {
    struct Snapshot { pid: u32, windows: Vec<Candidate> }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        let state = &mut *(param as *mut Snapshot);
        if let Some(bounds) = candidate(hwnd, state.pid) { state.windows.push(bounds); }
        1
    }
    let mut state = Snapshot { pid: unsafe { GetCurrentProcessId() }, windows: Vec::new() };
    if unsafe { EnumWindows(Some(visit), &mut state as *mut Snapshot as LPARAM) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Enumerate desktop windows");
    }
    Ok(state.windows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_on_one_monitor_only() {
        let primary = (0, 0, 2560, 1440);
        let secondary = (-1920, 0, 0, 1080);
        assert!(covers(primary, primary));
        assert!(!covers(primary, secondary));
        assert!(covers(secondary, secondary));
        assert!(!covers(secondary, primary));
    }
    #[test]
    fn excludes_partial_coverage_and_accepts_rounding() {
        let monitor = (0, 0, 1920, 1080);
        assert!(!covers((0, 0, 1920, 1040), monitor));
        assert!(!covers((0, 0, 960, 1080), monitor));
        assert!(covers((1, 1, 1919, 1079), monitor));
        assert!(!covers((0, 0, 0, 0), monitor));
    }
    #[test]
    fn maximized_covers_work_area_only_and_is_configurable() {
        let monitor = (0, 0, 1920, 1080);
        let work = (0, 0, 1920, 1040);
        let window = Candidate { bounds: work, borderless: false, maximized: true };
        assert_eq!(reason(&[window], monitor, work, true), Some(Reason::Maximized));
        assert_eq!(reason(&[window], monitor, work, false), None);
        assert_eq!(reason(&[window], (-1920, 0, 0, 1080), (-1920, 0, 0, 1040), true), None);
    }

    #[test]
    fn snapped_and_normal_windows_do_not_suspend() {
        let monitor = (0, 0, 1920, 1080);
        let work = (0, 0, 1920, 1040);
        let snapped = Candidate { bounds: (0, 0, 960, 1040), borderless: false, maximized: false };
        let normal = Candidate { bounds: work, borderless: false, maximized: false };
        assert_eq!(reason(&[snapped, normal], monitor, work, true), None);
        let partial = Candidate { maximized: true, ..snapped };
        assert_eq!(reason(&[partial], monitor, work, true), None);
    }

    #[test]
    fn fullscreen_remains_enabled_without_maximized_policy() {
        let monitor = (0, 0, 1920, 1080);
        let window = Candidate { bounds: monitor, borderless: true, maximized: false };
        assert_eq!(reason(&[window], monitor, (0, 0, 1920, 1040), false), Some(Reason::Fullscreen));
    }

    #[test]
    fn spanning_window_covers_both_monitors() {
        let window = (-1920, 0, 2560, 1440);
        assert!(covers(window, (-1920, 0, 0, 1080)));
        assert!(covers(window, (0, 0, 2560, 1440)));
    }
}
