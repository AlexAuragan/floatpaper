//! Conservative fullscreen detection for the current interactive desktop.
//! A visible, non-cloaked, opaque, borderless top-level window must cover
//! the entire monitor. Ordinary maximized windows retain their caption.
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

unsafe fn candidate(hwnd: HWND, own_pid: u32) -> Option<Bounds> {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 { return None; }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == own_pid { return None; }

    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    // Captioned/maximized apps and tool/transparent/layered overlays are
    // intentionally ignored: coverage cannot establish their opacity.
    if style & WS_CHILD != 0 || style & WS_CAPTION == WS_CAPTION ||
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
    Some((rect.left, rect.top, rect.right, rect.bottom))
}

pub fn fullscreen_windows() -> Result<Vec<Bounds>> {
    struct Snapshot { pid: u32, windows: Vec<Bounds> }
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
    fn spanning_window_covers_both_monitors() {
        let window = (-1920, 0, 2560, 1440);
        assert!(covers(window, (-1920, 0, 0, 1080)));
        assert!(covers(window, (0, 0, 2560, 1440)));
    }
}
