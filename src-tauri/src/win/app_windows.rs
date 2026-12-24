//! The open windows of other apps: listing, focusing, moving and closing.
use super::*;
use std::ffi::c_void;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetAncestor, GetClassNameW, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindowAsync, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, SW_MINIMIZE,
    SW_RESTORE, WM_CLOSE, WS_EX_TOOLWINDOW,
};

pub(crate) unsafe fn is_application_window(hwnd: HWND) -> bool {
    IsWindowVisible(hwnd).as_bool()
        && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
        && GetWindow(hwnd, GW_OWNER).unwrap_or_default().is_invalid()
}

/// Enumerate only recognized agents. Never fetch a window title here.
/// A process with several windows needs a single image-path query per scan.
pub(crate) fn agent_windows() -> Vec<(&'static str, isize)> {
    #[derive(Default)]
    struct Scan {
        by_pid: std::collections::HashMap<u32, Option<&'static str>>,
        rows: Vec<(&'static str, isize)>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        if !is_application_window(hwnd) || GetWindowTextLengthW(hwnd) <= 0 {
            return TRUE;
        }
        let scan = &mut *(param.0 as *mut Scan);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let id = scan.by_pid.entry(pid).or_insert_with(|| {
            process_image_path(pid)
                .as_deref()
                .and_then(crate::agent_windows::provider)
        });
        if let Some(provider) = *id {
            scan.rows.push((provider, hwnd.0 as isize));
        }
        TRUE
    }
    let mut scan = Scan::default();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut scan as *mut _ as isize));
    }
    // Z-order changes on activation. Keep picker numbers stable while the
    // same windows are alive.
    scan.rows.sort_unstable();
    scan.rows
}

/// List visible, top-level application windows (skips tool/owned windows).
pub(crate) fn list_windows() -> Vec<WindowInfo> {
    let _com = shell_notify::ComApartment::new();
    let mut out: Vec<WindowInfo> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

pub(crate) unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<WindowInfo>);

    if !is_application_window(hwnd) {
        return TRUE;
    }

    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return TRUE;
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    if copied <= 0 {
        return TRUE;
    }
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let exe = process_image_path(pid).unwrap_or_default();
    let id = window_app_id(hwnd);
    // The frame of a Store app is a program of Windows; its id says which app.
    let named = if id.contains('!') {
        crate::pin_care::app_name(&format!("shell:AppsFolder\\{id}"))
    } else {
        crate::pin_care::app_name(&exe)
    };
    out.push(WindowInfo {
        hwnd: hwnd.0 as isize,
        title,
        app: named,
        exe,
        id,
    });
    TRUE
}

/// The AppUserModelID a window declares, as the taskbar reads it.
pub(super) unsafe fn window_app_id(hwnd: HWND) -> String {
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd)
        .map(|store| apps::app_user_model_id(&store))
        .unwrap_or_default()
}

/// On the screen or not, asked straight to Windows. Tauri's own getter goes
/// through the UI thread and waits for it: a watcher that asks several times a
/// second would keep that thread, and the page it draws, awake for nothing.
pub(crate) fn window_visible(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { IsWindowVisible(HWND(hwnd as *mut c_void)).as_bool() }
}

/// Physical pixels per CSS pixel on the window's display.
pub(crate) fn window_scale(hwnd: isize) -> f64 {
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(HWND(hwnd as *mut c_void)) };
    if dpi == 0 {
        1.0
    } else {
        f64::from(dpi) / 96.0
    }
}

/// The program of a window, remembered while it is the same window: the
/// foreground is looked at several times a second and rarely changes.
pub(crate) fn window_program(hwnd: HWND) -> String {
    static LAST: std::sync::Mutex<(isize, u32, String)> =
        std::sync::Mutex::new((0, 0, String::new()));
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if (last.0, last.1) != (hwnd.0 as isize, pid) || last.2.is_empty() {
        let path = unsafe { process_image_path(pid) }.unwrap_or_default();
        let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
        *last = (hwnd.0 as isize, pid, exe.to_string());
    }
    last.2.clone()
}

/// Full image path of a process id, lowercased. Uses the limited-information
/// query right so it works without elevation for most user processes.
pub(crate) unsafe fn process_image_path(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    // Longer than MAX_PATH: some programs live deep inside AppData.
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_FORMAT(0),
        windows::core::PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(handle);
    if ok && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    } else {
        None
    }
}

pub(crate) unsafe fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub(crate) fn window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

/// Hide a window from screen capture / recording (Discord, OBS, Teams, the Snip
/// tool…). WDA_EXCLUDEFROMCAPTURE (Win10 2004+) makes the window render normally
/// on screen but appear blank/absent to any capture — so Booki never shows up as
/// a shareable window and never covers what you're actually sharing.
pub(crate) fn set_capture_visible(hwnd: isize, visible: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let handle = HWND(hwnd as *mut c_void);
    let affinity = if visible {
        WDA_NONE
    } else {
        WDA_EXCLUDEFROMCAPTURE
    };
    unsafe {
        let _ = SetWindowDisplayAffinity(handle, affinity);
    }
}

/// Ask a window to close, exactly like its title-bar X: the app can still
/// prompt to save. Posted, so a busy app never blocks the dock.
pub(crate) fn close_window(hwnd: isize) -> bool {
    unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut c_void)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        )
        .is_ok()
    }
}

/// Bring a window to the foreground, restoring it if minimized.
pub(crate) fn focus_window(hwnd: isize) -> bool {
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        if IsIconic(handle).as_bool() {
            let _ = ShowWindowAsync(handle, SW_RESTORE);
        }
        SetForegroundWindow(handle).as_bool()
    }
}

/// A dock click on an app's only window: when that window is already the one
/// in front (the last foreground window outside Booki, or a dialog it owns),
/// minimize it like the taskbar does; otherwise bring it forward. Returns true
/// when it minimized.
pub(crate) fn toggle_window(hwnd: isize) -> bool {
    use std::sync::atomic::Ordering;
    let front = super::system_events::LAST_FOREGROUND.load(Ordering::Relaxed);
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let owner = GetAncestor(HWND(front as *mut c_void), GA_ROOTOWNER);
        let in_front = front != 0 && (front == hwnd || owner.0 as isize == hwnd);
        if in_front && IsWindowVisible(handle).as_bool() && !IsIconic(handle).as_bool() {
            let _ = ShowWindowAsync(handle, SW_MINIMIZE);
            super::system_events::LAST_FOREGROUND.store(0, Ordering::Relaxed);
            return true;
        }
    }
    focus_window(hwnd);
    false
}

/// Atomically resize + move a window in one SetWindowPos call (no intermediate
/// resized-but-not-yet-moved frame — that intermediate paint was the dock's
/// "blink" whenever a flyout or menu grew/shrank the window).
pub(crate) fn move_window(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let _ = SetWindowPos(handle, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Put a topmost window back on top of the topmost band without ever leaving
/// it. Toggling always-on-top off and on (the only way to make the window
/// layer re-apply it) dropped the window into the normal band for a moment,
/// so the dock blinked behind the active app every few seconds.
pub(crate) fn raise_topmost(hwnd: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE,
    };
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let _ = SetWindowPos(
            handle,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            // Of another thread: it is asked for and not waited for.
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
        );
    }
}
