//! What the person does to the bar. The window that draws it lets everything
//! through, so its shadow never takes a click; this one, that nobody sees,
//! is just as large as what can be touched.
use crate::win::link_drop;
use std::cell::{Cell, RefCell};
use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::RegisterDragDrop;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetMessagePos, LoadCursorW, RegisterClassW, SetCursor,
    SetForegroundWindow, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, CS_DBLCLKS,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_SIZEWE, LWA_ALPHA, MA_NOACTIVATE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WM_CAPTURECHANGED, WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS, WM_SYSKEYDOWN, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// The keys that were held.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// The key of Windows.
    pub win: bool,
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
    /// Its frame: another size, or its way out.
    Sized,
    Shut,
    /// A screen reader presses something, or puts the keyboard on it.
    Use(usize),
    Focus(usize),
}

thread_local! {
    static DONE: RefCell<Vec<(isize, Hand, Where)>> = const { RefCell::new(Vec::new()) };
    static AT: Cell<Where> = const { Cell::new(None) };
}
type Where = Option<[i32; 2]>;

/// What was done to a window since the last time. While a click is seen to,
/// the pointer is where it was then: it may be somewhere else by now.
pub(super) fn done(window: HWND) -> Done {
    let is_mine = |one: &mut (isize, Hand, Where)| one.0 == window.0 as isize;
    let all = DONE.with_borrow_mut(|done| done.extract_if(.., is_mine).collect::<Vec<_>>());
    Done(all.into_iter())
}
pub(super) struct Done(std::vec::IntoIter<(isize, Hand, Where)>);

impl Iterator for Done {
    type Item = Hand;
    fn next(&mut self) -> Option<Hand> {
        let next = self.0.next();
        AT.set(next.and_then(|(_, _, at)| at));
        next.map(|(_, hand, _)| hand)
    }
}
impl Drop for Done {
    fn drop(&mut self) {
        AT.set(None);
    }
}
/// Where the click that is being seen to was.
pub(super) fn clicked_at() -> Where {
    AT.get()
}

thread_local! {
    static SIZES: Cell<bool> = const { Cell::new(false) };
}
/// The pointer is on something that can be pulled to its sides, or not.
pub(super) fn sizes(on: bool) {
    if SIZES.replace(on) != on {
        point();
    }
}
fn point() {
    let which = if SIZES.get() { IDC_SIZEWE } else { IDC_ARROW };
    unsafe {
        if let Ok(shape) = LoadCursorW(None, which) {
            SetCursor(Some(shape));
        }
    }
}

/// Files came over a window.
pub(super) fn files_over(window: isize, over: bool) {
    DONE.with_borrow_mut(|done| done.push((window, Hand::Files(over), None)));
}

pub(super) fn held() -> Held {
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
    Held {
        shift: down(VK_SHIFT),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        win: down(VK_LWIN) || down(VK_RWIN),
    }
}

/// What a window hears that the bar and a panel hear alike.
pub(super) fn put(window: HWND, hand: Hand) {
    let clicks = matches!(
        hand,
        Hand::Down | Hand::Up(_) | Hand::Twice | Hand::Middle(_) | Hand::Menu
    );
    let at = clicks.then(|| {
        let at = unsafe { GetMessagePos() };
        [at as u16 as i16, (at >> 16) as u16 as i16].map(i32::from)
    });
    DONE.with_borrow_mut(|done| done.push((window.0 as isize, hand, at)));
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let turned = || f32::from((w.0 >> 16) as u16 as i16) / 120.0;
    let hand = match kind {
        WM_GETOBJECT => {
            return super::aloud::answer(window, w, l)
                .unwrap_or_else(|| DefWindowProcW(window, kind, w, l));
        }
        // A click on the bar takes the keyboard from nobody.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR if SIZES.get() => {
            point();
            return LRESULT(1);
        }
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
            super::motion::clocked("up");
            // Before the capture goes, or it would read as taken away.
            put(window, Hand::Up(held()));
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
    put(window, hand);
    if kind == WM_SYSKEYDOWN {
        return DefWindowProcW(window, kind, w, l);
    }
    LRESULT(0)
}

/// The main button is down right now, also where they are the other way round.
pub(super) fn pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_RBUTTON;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    let main = match unsafe { GetSystemMetrics(SM_SWAPBUTTON) } {
        0 => VK_LBUTTON,
        _ => VK_RBUTTON,
    };
    unsafe { GetAsyncKeyState(main.0.into()) < 0 }
}

pub(super) struct Hands {
    pub window: HWND,
}

impl Hands {
    pub(super) fn new(notch: bool) -> Result<Self> {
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
                &link_drop::target(notch.then_some(window.0 as isize)),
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

    /// Another window went away in the middle of a click, and Windows took the
    /// pointer from this one with it: the click goes on. True while the button
    /// is still down.
    pub(super) fn hold(&self) -> bool {
        let lost =
            |one: &mut (isize, Hand, Where)| one.0 == self.window.0 as isize && one.1 == Hand::Lost;
        DONE.with_borrow_mut(|done| done.retain_mut(|one| !lost(one)));
        let down = pressed();
        if down {
            unsafe { SetCapture(self.window) };
        }
        down
    }

    pub(super) fn let_go(&self) {
        let _ = unsafe { ReleaseCapture() };
    }

    /// Take the keyboard: the bar was called with it.
    pub(super) fn listen(&self) {
        let _ = unsafe { SetForegroundWindow(self.window) };
    }
}
