//! Put what is on the clipboard where somebody was writing: their window gets
//! the keyboard back, and is told the keys that paste.
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
};

/// It has had the keyboard this long: it is ready for what comes.
const SETTLES: Duration = Duration::from_millis(70);
/// Past this it is left copied and nothing else.
const WAITS: Duration = Duration::from_millis(1500);

/// Where somebody was, before Booki took the keyboard.
static CAME_FROM: AtomicIsize = AtomicIsize::new(0);

fn ours(window: HWND) -> bool {
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut owner)) };
    owner == std::process::id()
}
/// The desktop and the taskbar are not written in.
fn writes(window: HWND) -> bool {
    let mut name = [0_u16; 64];
    let long = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..long]);
    let bare = [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
    ];
    !name.is_empty() && !bare.contains(&name.as_str())
}

/// Call before a window of Booki is given the keyboard.
pub(crate) fn note_place() {
    let front = unsafe { GetForegroundWindow() };
    if front.is_invalid() || ours(front) {
        return;
    }
    let place = if writes(front) { front.0 as isize } else { 0 };
    CAME_FROM.store(place, Ordering::Relaxed);
}
/// Whether there is somewhere to paste.
pub(crate) fn has_place() -> bool {
    let window = HWND(CAME_FROM.load(Ordering::Relaxed) as _);
    !window.is_invalid() && unsafe { IsWindow(Some(window)) }.as_bool()
}

fn held() -> bool {
    [
        VK_RETURN,
        VK_CONTROL,
        VK_SHIFT,
        VK_MENU,
        VK_LWIN,
        VK_RWIN,
        VIRTUAL_KEY(1),
    ]
    .into_iter()
    .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}
fn key(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS::default()
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

/// Call from the thread that has the keyboard: only who has it can hand it on.
pub(crate) fn paste_there() {
    if !has_place() {
        return;
    }
    let place = CAME_FROM.load(Ordering::Relaxed);
    let _ = unsafe { SetForegroundWindow(HWND(place as _)) };
    std::thread::spawn(move || {
        let (from, mut since) = (Instant::now(), None);
        while from.elapsed() < WAITS {
            std::thread::sleep(Duration::from_millis(10));
            let there = unsafe { GetForegroundWindow() }.0 as isize == place;
            // A key that is still down would be written there, or send a
            // message that was not finished.
            if !there || held() {
                since = None;
                continue;
            }
            if since.get_or_insert_with(Instant::now).elapsed() < SETTLES {
                continue;
            }
            let keys = [
                key(VK_CONTROL, false),
                key(VK_V, false),
                key(VK_V, true),
                key(VK_CONTROL, true),
            ];
            unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
            return;
        }
        log::info!("clipboard: there was nowhere to paste; it is copied");
    });
}
