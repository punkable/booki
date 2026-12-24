//! What the person does to the bar. The window that draws it lets everything
//! through, so its shadow never takes a click; this one, that nobody sees,
//! is just as large as what can be touched.
use crate::win::link_drop;
use std::cell::RefCell;
use tauri::AppHandle;
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::RegisterDragDrop;
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, LoadCursorW, RegisterClassW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowPos, SetWindowTextW, ShowWindow, CS_DBLCLKS,
    EVENT_OBJECT_FOCUS, EVENT_OBJECT_NAMECHANGE, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW,
    LWA_ALPHA, MA_NOACTIVATE, OBJID_CLIENT, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WM_CAPTURECHANGED, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
    WM_SETFOCUS, WM_SYSKEYDOWN, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

/// The keys that were held.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hand {
    Moved,
    Left,
    Down,
    Up(Held),
    Twice,
    Middle(Held),
    Menu,
    Wheel(f32, Held),
    /// Something else took the pointer in the middle of it.
    Lost,
    Key(u16, Held),
    /// The keyboard came, or went.
    Keys(bool),
    /// Files are over it, or not any more.
    Files(bool),
    /// A letter was written.
    Letter(char),
    /// Another window was chosen.
    Away,
}

thread_local! {
    static DONE: RefCell<Vec<(isize, Hand)>> = const { RefCell::new(Vec::new()) };
}
/// What was done to a window since the last time.
pub(super) fn done(window: HWND) -> Vec<Hand> {
    let is_mine = |(own, _): &mut (isize, Hand)| *own == window.0 as isize;
    DONE.with_borrow_mut(|done| done.extract_if(.., is_mine).map(|(_, hand)| hand).collect())
}

/// Files came over a window.
pub(super) fn files_over(window: isize, over: bool) {
    DONE.with_borrow_mut(|done| done.push((window, Hand::Files(over))));
}

pub(super) fn held() -> Held {
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    Held {
        shift: down(VK_SHIFT),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
    }
}

/// What a window hears that the bar and a panel hear alike.
pub(super) fn put(window: HWND, hand: Hand) {
    DONE.with_borrow_mut(|done| done.push((window.0 as isize, hand)));
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let turned = || f32::from((w.0 >> 16) as u16 as i16) / 120.0;
    let hand = match kind {
        // A click on the bar takes the keyboard from nobody.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let mut leaving = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut leaving);
            Hand::Moved
        }
        WM_MOUSELEAVE => Hand::Left,
        WM_LBUTTONDOWN => {
            SetCapture(window);
            Hand::Down
        }
        WM_LBUTTONUP => {
            // Before the capture goes, or it would read as taken away.
            DONE.with_borrow_mut(|done| done.push((window.0 as isize, Hand::Up(held()))));
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_LBUTTONDBLCLK => Hand::Twice,
        WM_MBUTTONUP => Hand::Middle(held()),
        WM_RBUTTONUP => Hand::Menu,
        WM_MOUSEWHEEL => Hand::Wheel(-turned(), held()),
        WM_MOUSEHWHEEL => Hand::Wheel(turned(), held()),
        WM_CAPTURECHANGED => Hand::Lost,
        WM_KEYDOWN | WM_SYSKEYDOWN => Hand::Key(w.0 as u16, held()),
        WM_SETFOCUS => Hand::Keys(true),
        WM_KILLFOCUS => Hand::Keys(false),
        _ => return DefWindowProcW(window, kind, w, l),
    };
    DONE.with_borrow_mut(|done| done.push((window.0 as isize, hand)));
    if kind == WM_SYSKEYDOWN {
        return DefWindowProcW(window, kind, w, l);
    }
    LRESULT(0)
}

pub(super) struct Hands {
    pub window: HWND,
}

impl Hands {
    pub(super) fn new(app: &AppHandle, notch: bool) -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(message),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: w!("BookiHands"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("BookiHands"),
                w!("Booki"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            // Nothing at all would let the clicks through; this is not seen.
            SetLayeredWindowAttributes(window, COLORREF(0), 1, LWA_ALPHA)?;
            if let Err(error) = RegisterDragDrop(
                window,
                &link_drop::target(app, notch.then_some(window.0 as isize)),
            ) {
                log::warn!("bar: files cannot be dropped on it: {error}");
            }
            Ok(Self { window })
        }
    }

    pub(super) fn place(&self, [x, y, w, h]: [f32; 4], on_top: bool) {
        let above = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let [x, y, w, h] = [x, y, w, h].map(|side| side.round() as i32);
        let _ = unsafe { SetWindowPos(self.window, Some(above), x, y, w, h, how) };
    }

    pub(super) fn hide(&self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    pub(super) fn let_go(&self) {
        let _ = unsafe { ReleaseCapture() };
    }

    /// Take the keyboard: the bar was called with it.
    pub(super) fn listen(&self) {
        let _ = unsafe { SetForegroundWindow(self.window) };
    }

    /// What a screen reader says of what has the keyboard.
    pub(super) fn say(&self, what: &str) {
        let text: Vec<u16> = what.encode_utf16().chain([0]).collect();
        unsafe {
            let _ = SetWindowTextW(self.window, PCWSTR(text.as_ptr()));
            for event in [EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_FOCUS] {
                NotifyWinEvent(event, self.window, OBJID_CLIENT.0, 0);
            }
        }
    }
}

/// A point of the screen, seen from a window.
pub(super) fn from(window: HWND, [x, y]: [i32; 2]) -> [i32; 2] {
    let mut at = POINT { x, y };
    let _ = unsafe { ScreenToClient(window, &mut at) };
    [at.x, at.y]
}
