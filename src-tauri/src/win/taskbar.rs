//! Where the taskbar is and what it leaves free, and the pointer near an edge.
use super::*;
use std::ffi::c_void;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetWindowRect, IsWindowVisible,
};

/// Minimum visible tray thickness (px) before we treat an auto-hide taskbar as
/// "shown". Windows keeps a ~1–2 px peek when the bar is hidden; anything larger
/// means the user has revealed it and the dock/notch must rise with it.
pub(crate) const TASKBAR_VISIBLE_MIN_PX: i32 = 8;

/// Work area (screen minus the taskbar) of the monitor containing a point,
/// as (left, top, width, height). Used to keep the dock off the taskbar.
///
/// When the taskbar is set to auto-hide, Windows leaves `rcWork` equal to the
/// full monitor even while the bar is temporarily revealed. We also inset by
/// any *visible* `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` overlapping this
/// monitor so the dock and notch sit just above (or beside) the revealed bar
/// and slide back to the edge when it hides again. Windhawk mods that change
/// taskbar height are covered because we read the live tray HWND rect.
pub(crate) fn work_area(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    work_area_ex(x, y, true)
}

/// Like [`work_area`], but `follow_visible_tray` can disable the live tray
/// inset (useful when the user prefers a fixed screen-edge anchor).
pub(crate) fn work_area_ex(
    x: i32,
    y: i32,
    follow_visible_tray: bool,
) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return None;
        }
        let mut work = mi.rcWork;
        if follow_visible_tray {
            inset_visible_taskbars(&mut work, &mi.rcMonitor, hmon);
        }
        Some((
            work.left,
            work.top,
            (work.right - work.left).max(0),
            (work.bottom - work.top).max(0),
        ))
    }
}

/// True when the Windows taskbar is in auto-hide mode (any edge). Used to poll
/// work-area changes faster while the bar can slide over the screen without
/// changing `rcWork`.
pub(crate) fn taskbar_autohide() -> bool {
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    unsafe {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut data) as u32;
        (state & ABS_AUTOHIDE) != 0
    }
}

/// Shrink `work` so it stays clear of any currently visible taskbar band on
/// this monitor. Idempotent when the taskbar is always-visible (`rcWork`
/// already excludes it) and a no-op while an auto-hide bar is fully tucked away.
pub(crate) unsafe fn inset_visible_taskbars(work: &mut RECT, monitor: &RECT, hmon: HMONITOR) {
    for tray in tray_hwnds() {
        apply_tray_inset(work, monitor, hmon, tray);
    }
}

pub(crate) unsafe fn tray_hwnds() -> Vec<HWND> {
    let mut out = Vec::new();
    // Primary taskbar.
    let primary = wide("Shell_TrayWnd");
    if let Ok(hwnd) = FindWindowW(PCWSTR(primary.as_ptr()), PCWSTR::null()) {
        if !hwnd.0.is_null() {
            out.push(hwnd);
        }
    }
    // Secondary taskbars (multi-monitor). Enumerate by class — FindWindow only
    // returns the first match.
    let _ = EnumWindows(
        Some(enum_secondary_tray_proc),
        LPARAM(&mut out as *mut Vec<HWND> as isize),
    );
    out
}

pub(crate) unsafe extern "system" fn enum_secondary_tray_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    if n <= 0 {
        return TRUE;
    }
    let class = String::from_utf16_lossy(&buf[..n as usize]);
    if class == "Shell_SecondaryTrayWnd" {
        out.push(hwnd);
    }
    TRUE
}

pub(crate) unsafe fn apply_tray_inset(work: &mut RECT, monitor: &RECT, hmon: HMONITOR, tray: HWND) {
    // Prefer the tray's assigned monitor; fall back to the center point if the
    // shell reports null (rare during DPI/monitor transitions).
    let mut on_monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTONULL) == hmon;
    let mut wr = RECT::default();
    if GetWindowRect(tray, &mut wr).is_err() {
        return;
    }
    if !on_monitor {
        let cx = (wr.left + wr.right) / 2;
        let cy = (wr.top + wr.bottom) / 2;
        on_monitor = MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONULL) == hmon;
    }
    if !on_monitor {
        return;
    }

    // Visible intersection of the tray with this monitor.
    let ol = wr.left.max(monitor.left);
    let ot = wr.top.max(monitor.top);
    let or = wr.right.min(monitor.right);
    let ob = wr.bottom.min(monitor.bottom);
    if or <= ol || ob <= ot {
        return;
    }
    let tw = or - ol;
    let th = ob - ot;
    let mw = (monitor.right - monitor.left).max(1);
    let mh = (monitor.bottom - monitor.top).max(1);

    // Horizontal taskbar (top or bottom): spans most of the monitor width.
    if th >= TASKBAR_VISIBLE_MIN_PX && tw * 2 >= mw {
        let from_bottom = monitor.bottom - ot;
        let from_top = ob - monitor.top;
        if from_bottom <= from_top {
            work.bottom = work.bottom.min(ot);
        } else {
            work.top = work.top.max(ob);
        }
        return;
    }

    // Vertical taskbar (left or right): spans most of the monitor height.
    if tw >= TASKBAR_VISIBLE_MIN_PX && th * 2 >= mh {
        let from_left = or - monitor.left;
        let from_right = monitor.right - ol;
        if from_left <= from_right {
            work.left = work.left.max(or);
        } else {
            work.right = work.right.min(ol);
        }
    }
}

/// The display the pointer is on, by the name Tauri also gives it.
pub(crate) fn monitor_at_cursor() -> Option<String> {
    use windows::Win32::Graphics::Gdi::MONITORINFOEXW;
    let mut p = POINT::default();
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p).ok()?;
        let hmon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(hmon, &mut info as *mut _ as *mut MONITORINFO)
            .as_bool()
            .then(|| {
                let end = info
                    .szDevice
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(info.szDevice.len());
                String::from_utf16_lossy(&info.szDevice[..end])
            })
    }
}

/// True when the cursor is within `pad` physical px of the window's rect,
/// visible or not. Lets a notch that stepped aside come back on approach.
pub(crate) fn cursor_near_window(hwnd: isize, pad: i32) -> bool {
    cursor_distance(hwnd).is_some_and(|distance| distance <= pad)
}

pub(crate) fn cursor_distance(hwnd: isize) -> Option<i32> {
    cursor_from(window_rect(hwnd)?)
}

/// How far the pointer is from a rectangle on the screen; 0 inside it.
pub(crate) fn cursor_from((left, top, right, bottom): (i32, i32, i32, i32)) -> Option<i32> {
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? };
    Some(
        0.max(left - p.x)
            .max(p.x - right)
            .max(top - p.y)
            .max(p.y - bottom),
    )
}

/// Is the OS cursor inside any of the given window-relative CSS-px rects?
/// `all` short-circuits to "the whole window is interactive" (used during
/// internal drags and the edge-move overlay). Returns None while the window
/// is hidden so the watcher can idle.
pub(crate) fn cursor_in_rects(
    hwnd: isize,
    rects: &[(f64, f64, f64, f64)],
    all: bool,
) -> Option<bool> {
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        if !IsWindowVisible(handle).as_bool() {
            return None;
        }
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_err() {
            return None;
        }
        let mut wr = RECT::default();
        if GetWindowRect(handle, &mut wr).is_err() {
            return None;
        }
        if p.x < wr.left || p.x >= wr.right || p.y < wr.top || p.y >= wr.bottom {
            return Some(false);
        }
        if all {
            return Some(true);
        }
        let dpi = GetDpiForWindow(handle);
        let dpr = if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 };
        let cx = (p.x - wr.left) as f64 / dpr;
        let cy = (p.y - wr.top) as f64 / dpr;
        Some(
            rects
                .iter()
                .any(|&(x, y, w, h)| cx >= x && cx < x + w && cy >= y && cy < y + h),
        )
    }
}

/// True when the cursor is pressed against the given screen edge, within the
/// middle 70% of that edge (the corners stay free — they're hot spots for
/// window buttons and the Start corner). Used to reveal a hidden dock. Only the
/// edge of the monitor `window` is on counts (0 = any).
pub(crate) fn cursor_at_edge(edge: &str, window: isize) -> bool {
    unsafe {
        let mut p = POINT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p).is_err() {
            return false;
        }
        let hmon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        if window != 0
            && MonitorFromWindow(HWND(window as *mut c_void), MONITOR_DEFAULTTONEAREST) != hmon
        {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        let r = mi.rcMonitor;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let in_x = p.x >= r.left + w * 15 / 100 && p.x <= r.right - w * 15 / 100;
        let in_y = p.y >= r.top + h * 15 / 100 && p.y <= r.bottom - h * 15 / 100;
        match edge {
            "top" => p.y <= r.top + 1 && in_x,
            "left" => p.x <= r.left + 1 && in_y,
            "right" => p.x >= r.right - 2 && in_y,
            _ => p.y >= r.bottom - 2 && in_x,
        }
    }
}
