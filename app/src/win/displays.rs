//! The screens, asked of Windows and not of the pages' thread: whoever draws
//! never waits for a page that is still coming.
use crate::dock_window::Display;
use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

const PRIMARY: u32 = 1; // MONITORINFOF_PRIMARY

/// In the order Windows tells them, which is the one that is kept.
pub(crate) fn displays() -> Vec<Display> {
    unsafe extern "system" fn one(screen: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        let all = &mut *(all.0 as *mut Vec<Display>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(screen, (&raw mut info).cast()).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let area = info.monitorInfo.rcMonitor;
            let name = info.szDevice.iter().take_while(|letter| **letter != 0);
            let name: Vec<u16> = name.copied().collect();
            all.push(Display {
                name: String::from_utf16_lossy(&name),
                at: [area.left, area.top],
                size: [area.right - area.left, area.bottom - area.top].map(i32::unsigned_abs),
                scale: f64::from(x) / 96.0,
                primary: info.monitorInfo.dwFlags & PRIMARY != 0,
            });
        }
        BOOL(1)
    }
    let mut all: Vec<Display> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(one), LPARAM((&raw mut all) as isize)) };
    all
}
