//! The program's own thread on Windows. A window nobody sees receives what
//! Windows has to say to all of Booki: the icon by the clock, the shortcuts, a
//! second Booki that was opened, and that the session ends.
use super::keys::Shortcut;
use super::AppHandle;
use crate::native_text;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{Result, HSTRING, PCSTR, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::*;

type Work = Box<dyn FnOnce() + Send>;
static WORK: Mutex<VecDeque<Work>> = Mutex::new(VecDeque::new());
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Explorer began again: its icons have to be given to it again.
static EXPLORER: AtomicU32 = AtomicU32::new(0);

const DO: u32 = WM_APP;
const TRAY: u32 = WM_APP + 1;
const END: u32 = WM_APP + 2;
/// What a second Booki says it carries.
const ARGS: usize = 0xB00C1;
/// The icon among the resources of the program (build.rs).
/// Beside the clock she has no tile: it is `tray.ico`.
const TRAY_ICON: u16 = 32513;
/// With the keyboard: Windows' own name for it is not in the bindings.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

thread_local! {
    /// The shortcuts that are ours now, by the number Windows calls them.
    static KEYS: RefCell<Vec<Option<Shortcut>>> = const { RefCell::new(Vec::new()) };
}

fn class() -> HSTRING {
    HSTRING::from(format!("BookiHost {}", super::ID))
}
fn window() -> Option<HWND> {
    let window = WINDOW.load(Ordering::Acquire);
    (window != 0).then_some(HWND(window as *mut c_void))
}

/// Done by the program's own thread, when it can.
fn there(work: impl FnOnce() + Send + 'static) {
    let Some(window) = window() else { return };
    let mut all = WORK.lock().unwrap_or_else(|e| e.into_inner());
    all.push_back(Box::new(work));
    drop(all);
    let _ = unsafe { PostMessageW(Some(window), DO, WPARAM(0), LPARAM(0)) };
}
/// The same, and what it answers. None if it takes too long: it is never
/// waited for without end.
fn asked<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tells, hears) = channel();
    there(move || drop(tells.send(work())));
    hears.recv_timeout(Duration::from_secs(5)).ok()
}

pub(super) fn end() {
    if let Some(window) = window() {
        let _ = unsafe { PostMessageW(Some(window), END, WPARAM(0), LPARAM(0)) };
    }
}

// ─────────────────────────────── Only one ───────────────────────────────

/// Whether this Booki is the only one. If there is another it is told what
/// this one was opened with, and this one has nothing to do.
pub(crate) fn only_one() -> bool {
    unsafe {
        let name = HSTRING::from(format!("{}-one", super::ID));
        // Kept until the program ends, which is what it is for.
        let Ok(_mine) = CreateMutexW(None, true, &name) else {
            return true;
        };
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        // It may be beginning, and have no window yet.
        for _ in 0..40 {
            if let Ok(other) = FindWindowW(&class(), PCWSTR::null()) {
                tell(other);
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }
}

/// Of another Booki: the one that is open ends as if its person had asked.
pub(crate) fn ask_to_end() {
    unsafe {
        let Ok(other) = FindWindowW(&class(), PCWSTR::null()) else {
            return;
        };
        let _ = PostMessageW(Some(other), END, WPARAM(0), LPARAM(0));
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            if !IsWindow(Some(other)).as_bool() {
                return;
            }
        }
    }
}

fn tell(other: HWND) {
    let all: Vec<String> = std::env::args().collect();
    let mut bytes = all.join("\0").into_bytes();
    let carried = COPYDATASTRUCT {
        dwData: ARGS,
        cbData: bytes.len() as u32,
        lpData: bytes.as_mut_ptr().cast(),
    };
    unsafe {
        let mut of = 0;
        GetWindowThreadProcessId(other, Some(&mut of));
        // The person opened this one: the other may come to the front.
        let _ = AllowSetForegroundWindow(of);
        let mut answer = 0;
        SendMessageTimeoutW(
            other,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM((&raw const carried) as isize),
            SMTO_ABORTIFHUNG,
            5000,
            Some(&mut answer),
        );
    }
}

/// Another Booki was opened with these.
unsafe fn heard(carried: LPARAM) -> bool {
    let Some(carried) = (carried.0 as *const COPYDATASTRUCT).as_ref() else {
        return false;
    };
    if carried.dwData != ARGS || carried.lpData.is_null() || carried.cbData > 1 << 20 {
        return false;
    }
    let bytes = std::slice::from_raw_parts(carried.lpData.cast::<u8>(), carried.cbData as usize);
    let args: Vec<String> = String::from_utf8_lossy(bytes)
        .split('\0')
        .map(str::to_string)
        .collect();
    // The other one waits for an answer: what it asks is done after it.
    there(move || {
        let _ = crate::handle_pin_argv(&AppHandle, &args);
        crate::reveal_running_dock();
    });
    true
}

// ─────────────────────────── The icon by the clock ──────────────────────

fn icon_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

/// False while Windows has no place for it: at sign-in Explorer comes later.
fn put_icon(window: HWND) -> bool {
    unsafe {
        let mut data = icon_data(window);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = TRAY;
        let side = GetSystemMetrics(SM_CXSMICON);
        let own = GetModuleHandleW(None).ok();
        let name = PCWSTR(TRAY_ICON as usize as *const u16);
        let own = own.map(|own| HINSTANCE(own.0));
        if let Ok(icon) = LoadImageW(own, name, IMAGE_ICON, side, side, LR_SHARED) {
            data.hIcon = HICON(icon.0);
        }
        let name = super::NAME.encode_utf16().take(data.szTip.len() - 1);
        for (place, letter) in data.szTip.iter_mut().zip(name) {
            *place = letter;
        }
        // One that was there of this very window would refuse a second.
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
        let there = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
        if there {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
        there
    }
}

/// Booki runs without it, and keeps trying for a while.
fn keep_icon() {
    std::thread::spawn(|| {
        for wait in [0, 2, 5, 10, 20, 40, 60] {
            std::thread::sleep(Duration::from_secs(wait));
            if asked(|| window().is_some_and(put_icon)).unwrap_or(false) {
                return;
            }
        }
        log::warn!("Windows has no place for the icon by the clock");
    });
}

fn menu(window: HWND, [x, y]: [i32; 2]) {
    const SHOW: usize = 1;
    const SETTINGS: usize = 2;
    const QUIT: usize = 3;
    let text = native_text::text(native_text::current());
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, says) in [(SHOW, text.toggle), (SETTINGS, text.settings)] {
            let _ = AppendMenuW(menu, MF_STRING, id, &HSTRING::from(says));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, QUIT, &HSTRING::from(text.quit));
        // Without this it would stay when something else is pressed.
        let _ = SetForegroundWindow(window);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenuEx(menu, how.0, x, y, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match chosen.0 as usize {
            SHOW => crate::toggle_dock(),
            SETTINGS => crate::open_settings_window(),
            QUIT => {
                log::info!("Booki was closed from the notification area");
                end();
            }
            _ => {}
        }
    }
}

/// Menus of Windows in the theme of Windows: it has no name for it.
fn dark_menus() {
    unsafe {
        let Ok(library) = LoadLibraryW(windows::core::w!("uxtheme.dll")) else {
            return;
        };
        let nth = |nth: usize| GetProcAddress(library, PCSTR(nth as *const u8));
        if let (Some(choose), Some(flush)) = (nth(135), nth(136)) {
            let choose: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(choose);
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            choose(1); // the one that apps have
            flush();
        }
    }
}

/// The language of the settings, from now on.
pub(crate) fn follow_language() {
    let language = native_text::resolve(&crate::config::snapshot().language);
    native_text::set_current(language);
}

// ─────────────────────────────── Shortcuts ──────────────────────────────

/// Windows gives each one to a single program. Err: another one has it.
pub(crate) fn take(shortcut: Shortcut) -> std::result::Result<(), String> {
    let took = asked(move || {
        KEYS.with_borrow_mut(|all| {
            let free = all.iter().position(Option::is_none);
            let at = free.unwrap_or_else(|| {
                all.push(None);
                all.len() - 1
            });
            let mods = HOT_KEY_MODIFIERS(shortcut.mods) | MOD_NOREPEAT;
            unsafe { RegisterHotKey(window(), at as i32 + 1, mods, shortcut.key) }
                .map(|()| all[at] = Some(shortcut))
                .map_err(|error| error.message())
        })
    });
    took.unwrap_or_else(|| Err("Windows did not answer".into()))
}
pub(crate) fn leave(shortcut: Shortcut) {
    leave_those(move |one| one == shortcut);
}
pub(crate) fn leave_all() {
    leave_those(|_| true);
}
fn leave_those(which: impl Fn(Shortcut) -> bool + Send + 'static) {
    asked(move || {
        KEYS.with_borrow_mut(|all| {
            for (at, one) in all.iter_mut().enumerate() {
                if one.is_some_and(&which) {
                    *one = None;
                    let _ = unsafe { UnregisterHotKey(window(), at as i32 + 1) };
                }
            }
        });
    });
}

// ─────────────────────────────── The thread ─────────────────────────────

unsafe extern "system" fn hears(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match what {
        DO => loop {
            let work = WORK.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            let Some(work) = work else { break };
            work();
        },
        TRAY => {
            // Where it was, as two signed halves.
            let at = [w.0 as u16 as i16, (w.0 >> 16) as u16 as i16].map(i32::from);
            match l.0 as u32 & 0xffff {
                WM_CONTEXTMENU => menu(window, at),
                NIN_SELECT | NIN_KEYSELECT => crate::toggle_dock(),
                WM_LBUTTONDBLCLK => crate::open_settings_window(),
                _ => {}
            }
        }
        WM_HOTKEY => {
            let of = |all: &Vec<Option<Shortcut>>| all.get(w.0.wrapping_sub(1)).copied().flatten();
            if let Some(shortcut) = KEYS.with_borrow(of) {
                crate::hotkeys::pressed(&shortcut);
            }
        }
        WM_COPYDATA => return LRESULT(heard(l).into()),
        END => PostQuitMessage(0),
        WM_ENDSESSION if w.0 != 0 => super::ending(),
        what if what != 0 && what == EXPLORER.load(Ordering::Relaxed) => keep_icon(),
        _ => return DefWindowProcW(window, what, w, l),
    }
    LRESULT(0)
}

fn make() -> Result<HWND> {
    unsafe {
        let own = GetModuleHandleW(None)?;
        let class = class();
        let how = WNDCLASSW {
            lpfnWndProc: Some(hears),
            hInstance: own.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&how);
        // A real one, not one only for messages: what is told to all the
        // windows would not reach it.
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            &class,
            &HSTRING::from(super::NAME),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(own.into()),
            None,
        )?;
        EXPLORER.store(
            RegisterWindowMessageW(windows::core::w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        Ok(window)
    }
}

/// `begin` and then what Windows says, until Booki ends.
pub(crate) fn run(begin: impl FnOnce(&AppHandle)) {
    let window = match make() {
        Ok(window) => window,
        Err(error) => {
            log::error!("Booki has no window to hear Windows with: {error}");
            return;
        }
    };
    WINDOW.store(window.0 as isize, Ordering::Release);
    dark_menus();
    keep_icon();
    begin(&AppHandle);
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
    }
    super::ending();
    // Whoever is in the middle of something does not hold it up.
    std::process::exit(0);
}
