//! A window that shows a sheet: a menu, a notice, a group, the launcher.
//! Windows gives it round corners and a shadow, and it closes when another
//! window is chosen, like Windows' own.
use super::draw::Find;
use super::field::{Edit, Field};
use super::grow::{self, Grow, Was};
use super::hands::{self, Hand, Held};
use super::paint::{Corner, Paint};
use super::parts::{self, Mood, NOTED, PAPER, WRITTEN};
use super::sheet::{Act, Look, Menu, Sheet, Way};
use super::skin::{Back, Finish, Skin};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::core::{h, w, Interface, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, LOGFONTW, MONITORINFO,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::Ime::{
    ImmGetContext, ImmNotifyIME, ImmReleaseContext, ImmSetCompositionFontW,
    ImmSetCompositionWindow, CFS_POINT, COMPOSITIONFORM, CPS_CANCEL, NI_COMPOSITIONSTR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_A, VK_APPS,
    VK_BACK, VK_BROWSER_BACK, VK_C, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_HOME,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP, VK_V, VK_X,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCaretBlinkTime, GetClassNameW,
    GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageExtraInfo, GetWindowLongPtrW,
    IsIconic, IsZoomed, KillTimer, LoadCursorW, LoadIconW, RegisterClassW, SendMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    SystemParametersInfoW, CS_DBLCLKS, GWL_EXSTYLE, GWL_STYLE, HTCLIENT, HWND_NOTOPMOST,
    HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_IBEAM, MA_NOACTIVATE, MINMAXINFO,
    SET_WINDOW_POS_FLAGS, SPI_GETWHEELSCROLLLINES, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WA_INACTIVE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR,
    WM_CLOSE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_GETOBJECT,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WM_SIZE, WM_SYSCHAR,
    WM_SYSKEYDOWN, WM_TIMER, WM_XBUTTONUP, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP,
    WS_THICKFRAME,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionRoundedRectangleGeometry, CompositionSurfaceBrush,
    ContainerVisual, SpriteVisual,
};
use windows_numerics::{Vector2, Vector3};

/// How the caret blinks, as Windows is told to; None: it does not.
fn blink() -> Option<u128> {
    let each = unsafe { GetCaretBlinkTime() };
    (each > 0 && each != u32::MAX).then_some(u128::from(each.max(100)))
}
/// Notches of the wheel are this many lines here, unless Windows says others.
const LINES: u32 = 3;
/// How far one notch goes, in heights of a usual one. None: a whole page.
fn notch() -> Option<f32> {
    let mut lines = LINES;
    let how = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let to = Some((&raw mut lines).cast());
    let _ = unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, to, how) };
    (lines != u32::MAX).then_some(lines.min(30) as f32 / LINES as f32)
}
/// How much bigger Windows was told to make what is read, in hundredths.
static READ_AT: AtomicU32 = AtomicU32::new(100);
pub(super) fn read_at(percent: f32) {
    READ_AT.store((percent.clamp(100.0, 160.0)) as u32, Ordering::Relaxed);
}
/// The scale of a window with a frame: of its screen, and of its reader.
fn scale_of(window: HWND) -> f32 {
    let dots = unsafe { GetDpiForWindow(window) } as f32 / 96.0;
    dots * READ_AT.load(Ordering::Relaxed) as f32 / 100.0
}
thread_local! {
    /// The window whose pointer is over something that is written in.
    static WRITES: Cell<isize> = const { Cell::new(0) };
    /// The press that goes on is of a finger.
    static FINGER: Cell<bool> = const { Cell::new(false) };
}
/// What Windows signs the presses of a finger with, and not those of a pen.
fn by_finger() -> bool {
    let sign = unsafe { GetMessageExtraInfo() }.0 as u32;
    sign & 0xffff_ff80 == 0xff51_5780
}

/// What someone did to a panel that is for others to do.
#[derive(Debug)]
pub(super) enum Used {
    /// A cell was used, with the keys that were held.
    Act(usize, Act, Held),
    /// It was slid with the arrows, by this much of it all.
    Nudge(usize, Act, f32),
    /// Its menu was asked for.
    Menu(Option<Menu>),
    /// It was pressed where there is nothing.
    Blank,
    /// What is written changed.
    Wrote(String),
    /// Return, while writing.
    Entered(Held),
    /// A key that means nothing here.
    Key(u16, Held),
    /// A cell is being taken somewhere; it goes on, and is let go, or not.
    Take(usize),
    Carry,
    Drop,
    Lost,
    /// Ctrl and the wheel.
    Zoom(f32),
    /// Another window was chosen.
    Away,
    /// It has another size.
    Sized,
    Close,
}

struct Press {
    cell: Option<usize>,
    from: [i32; 2],
    /// Where in the field the selection began.
    writing: bool,
    /// Where the page was, when a finger or its bar takes it along.
    page: f32,
    takes: Takes,
}
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    Nothing,
    /// A finger that may still be a press.
    Maybe,
    Page,
    Bar,
}

/// A body on the screen, in pixels: where, how round, and what is in it.
#[derive(Clone, Debug, Default)]
pub(super) struct Body {
    pub at: [f32; 4],
    pub round: f32,
    pub has: Vec<Was>,
    /// What it goes into is there already: it is not seen to arrive.
    pub melts: bool,
}

/// What another window needs to be seen going.
pub(super) enum Leave {
    /// It is folded, just as it was painted.
    Folds(Still),
    /// It goes into something else, that it becomes.
    Grows(Box<Going>),
}
pub(super) struct Going {
    grow: Grow,
    at: [f32; 2],
    sheet: Sheet,
    scale: f32,
    radius: f32,
    dense: f32,
}

/// A panel as it is on the screen: its picture, where its window is, and in it
/// its body.
#[derive(Clone)]
pub(super) struct Still {
    picture: CompositionDrawingSurface,
    size: [f32; 2],
    room: [f32; 4],
    body: ([f32; 4], f32),
    /// Where it goes back to, and how small it is there.
    into: ([f32; 2], f32),
    from: [f32; 2],
    scale: f32,
}

/// The corner of what hangs from the bar: near the one of the bar itself.
pub(super) const ROUND: f32 = 18.0;

/// It opens, or is shut, moved by Windows.
#[derive(Clone, Copy, Debug)]
struct Fold {
    opens: bool,
    from: [f32; 2],
    small: f32,
    since: Instant,
    long: Duration,
}
impl Fold {
    fn now(&self) -> [f32; 2] {
        let gone = Instant::now().saturating_duration_since(self.since);
        let time = gone.as_secs_f32() / self.long.as_secs_f32();
        grow::fold(self.opens, self.from, self.small, time)
    }
    fn done(&self) -> bool {
        Instant::now().saturating_duration_since(self.since) >= self.long
    }
}
/// The window that is seen to go is there this much after it is asked for: the
/// other one is still under it.
const HANDS_OVER: Duration = Duration::from_millis(34);

thread_local! {
    /// Something was shut, and the frames of its going are to be drawn.
    static LEAVES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// What was shut last, and when. The next one that opens at once is the
    /// same body with other things in it.
    static LAST: std::cell::RefCell<Option<(Body, Instant)>> =
        const { std::cell::RefCell::new(None) };
}
/// So soon after another was shut, one is opened in its place.
const NEXT: Duration = Duration::from_millis(60);
pub(super) fn something_leaves() -> bool {
    LEAVES.take()
}

pub(super) struct Panel {
    window: HWND,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    blur: Option<(SpriteVisual, CompositionRoundedRectangleGeometry)>,
    /// What it is painted with now.
    back: Back,
    page: SpriteVisual,
    surface: Option<(CompositionDrawingSurface, [f32; 2])>,
    /// The one that is seen.
    seen: Option<(CompositionDrawingSurface, [f32; 2])>,
    /// The page in its new size, that is seen once it is painted; until then
    /// what there was stays, where it was.
    fresh: Option<CompositionSurfaceBrush>,
    /// The window is to go where the sheet is now.
    goes: bool,
    /// On its way from one size to another; where the window is meanwhile.
    grows: Option<Grow>,
    room: [f32; 4],
    /// Windows has to know how what there is hangs from the window before that
    /// one moves: a picture of the screen goes by first.
    holds: bool,
    /// It has grown, and its window is to be as large as it.
    ends: bool,
    /// It opens once it is painted.
    opens: bool,
    folds: Option<Fold>,
    /// What it is called from, or the body it comes out of.
    pub origin: Option<[f32; 2]>,
    pub born: Option<Body>,
    /// What it goes back into when it is shut.
    pub back_to: Option<Body>,
    /// It was shut and is still seen to go: how many pictures of the screen
    /// are left when another window does it for it.
    leaving: Option<u8>,
    /// It is painted as it was for this many pictures of the screen: until the
    /// one it stands for is gone.
    stands: u8,
    /// How dense it is, when it is the picture of another.
    thick: Option<f32>,
    pub sheet: Sheet,
    pub at: [f32; 2],
    scale: f32,
    pub over: Option<usize>,
    /// Where the cell under the hand is, and since when it is.
    lit: ([f32; 4], Instant),
    pub focus: Option<usize>,
    /// The keyboard was used: its place is shown.
    keys: bool,
    pub scroll: f32,
    wanted: f32,
    press: Option<Press>,
    /// Letters that had no field yet.
    loose: String,
    /// What was taken from it is in the hand.
    carries: bool,
    /// Where what is carried would go.
    pub mark: Option<[f32; 4]>,
    /// As Windows rounds its own menus and panels, or more.
    radius: f32,
    /// Nothing moves on this PC, and which way the bar is.
    pub calm: bool,
    /// It fades where it is, and does not grow nor turn into another.
    pub simple: bool,
    pub from: [f32; 2],
    pub shown: bool,
    /// It does not take the keyboard: a notice.
    quiet: bool,
    /// It is a window like any other: with its frame, and as big as it is made.
    framed: bool,
    dirty: bool,
    written_at: Instant,
    /// When it opened.
    shown_at: Instant,
    shift: f32,
    /// The caret goes to another line: the key, and whether it chooses.
    line_way: Option<(u16, bool)>,
    /// How the text was when the caret was last brought into sight.
    followed: Option<Instant>,
}

/// A letter Windows gives, which may come in two halves (an emoji).
fn letter(unit: u16) -> Option<char> {
    thread_local!(static HALF: std::cell::Cell<u16> = const { std::cell::Cell::new(0) });
    let first = HALF.replace(0);
    if (0xd800..0xdc00).contains(&unit) {
        HALF.set(unit);
        return None;
    }
    let both = [first, unit];
    let units = if first == 0 { &both[1..] } else { &both[..] };
    char::decode_utf16(units.iter().copied()).next()?.ok()
}

thread_local! {
    /// A shortcut is being listened for: Alt belongs to it too.
    static LISTENS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// The timer of a window that is being moved.
const TURNS: usize = 7;

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let quiet = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0;
    let framed = GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0;
    match kind {
        WM_SIZE if framed => hands::put(window, Hand::Sized),
        WM_CLOSE if framed => hands::put(window, Hand::Shut),
        // The one with a frame stays when another window is chosen.
        WM_ACTIVATE if framed => return DefWindowProcW(window, kind, w, l),
        // Moving or sizing it keeps this thread busy: the bar goes on.
        WM_ENTERSIZEMOVE => drop(SetTimer(Some(window), TURNS, 15, None)),
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(window), TURNS);
        }
        WM_TIMER if w.0 == TURNS => super::screen::turn_meanwhile(),
        WM_GETMINMAXINFO if framed => {
            let least = super::prefs::LEAST.map(|side| (side * scale_of(window)) as i32);
            let how = &mut *(l.0 as *mut MINMAXINFO);
            // With its frame around, and never more than there is.
            let room = how.ptMaxSize;
            how.ptMinTrackSize = POINT {
                x: (least[0] + 16).min(room.x),
                y: (least[1] + 40).min(room.y),
            };
        }
        WM_DPICHANGED if framed => {
            let to = *(l.0 as *const RECT);
            let how = SWP_NOACTIVATE | SWP_NOZORDER;
            let (w, h) = (to.right - to.left, to.bottom - to.top);
            let _ = SetWindowPos(window, None, to.left, to.top, w, h, how);
            hands::put(window, Hand::Sized);
        }
        // Alt and the arrows move what is in a list.
        WM_SYSKEYDOWN if framed && [VK_UP.0, VK_DOWN.0].contains(&(w.0 as u16)) => {
            hands::put(window, Hand::Key(w.0 as u16, hands::held()));
        }
        WM_SYSKEYDOWN | WM_SYSCHAR if LISTENS.get() => {
            if kind == WM_SYSKEYDOWN {
                hands::put(window, Hand::Key(w.0 as u16, hands::held()));
            }
        }
        WM_GETOBJECT => {
            return super::aloud::answer(window, w, l)
                .unwrap_or_else(|| DefWindowProcW(window, kind, w, l));
        }
        WM_MOUSEACTIVATE if quiet => return LRESULT(MA_NOACTIVATE as isize),
        WM_ACTIVATE if (w.0 & 0xffff) as u32 == WA_INACTIVE => hands::put(window, Hand::Away),
        WM_CHAR => {
            if let Some(letter) = letter(w.0 as u16) {
                hands::put(window, Hand::Letter(letter));
            }
        }
        WM_MOUSEMOVE => {
            let mut leaving = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut leaving);
            hands::put(window, Hand::Moved);
        }
        windows::Win32::UI::Controls::WM_MOUSELEAVE => hands::put(window, Hand::Left),
        WM_SETCURSOR if l.0 as u16 == HTCLIENT as u16 && WRITES.get() == window.0 as isize => {
            if let Ok(line) = LoadCursorW(None, IDC_IBEAM) {
                SetCursor(Some(line));
            }
            return LRESULT(1);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(window);
            FINGER.set(by_finger());
            hands::put(window, Hand::Down);
            if kind == WM_LBUTTONDBLCLK {
                hands::put(window, Hand::Twice);
            }
        }
        WM_LBUTTONUP => {
            hands::put(window, Hand::Up(hands::held()));
            let _ = ReleaseCapture();
        }
        WM_MBUTTONUP => hands::put(window, Hand::Middle(hands::held())),
        WM_RBUTTONUP => hands::put(window, Hand::Menu),
        WM_MOUSEWHEEL => {
            let turned = f32::from((w.0 >> 16) as u16 as i16) / 120.0;
            hands::put(window, Hand::Wheel(-turned, hands::held()));
        }
        WM_CAPTURECHANGED => hands::put(window, Hand::Lost),
        WM_KEYDOWN => hands::put(window, Hand::Key(w.0 as u16, hands::held())),
        // With Alt: what moves a row, and the way back.
        WM_SYSKEYDOWN if framed && [VK_UP.0, VK_DOWN.0, VK_LEFT.0].contains(&(w.0 as u16)) => {
            hands::put(window, Hand::Key(w.0 as u16, hands::held()));
        }
        WM_XBUTTONUP if framed && (w.0 >> 16) as u16 == 1 => {
            hands::put(window, Hand::Key(VK_BROWSER_BACK.0, hands::held()));
            return LRESULT(1);
        }
        WM_SYSKEYDOWN if w.0 as u16 == VK_F10.0 => {
            hands::put(window, Hand::Key(w.0 as u16, hands::held()));
        }
        _ => return DefWindowProcW(window, kind, w, l),
    }
    LRESULT(0)
}

impl Panel {
    pub(super) fn new(paint: &Paint, quiet: bool) -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(message),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: w!("BookiPanel"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let mut how = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
            if quiet {
                how |= WS_EX_NOACTIVATE;
            }
            let window = CreateWindowExW(
                how,
                w!("BookiPanel"),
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
            let set = |what, value: *const c_void| {
                let _ = DwmSetWindowAttribute(window, what, value, 4);
            };
            let on = BOOL(1);
            let corners = DWMWCP_ROUND;
            set(DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast());
            set(DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const on).cast());
            set(DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast());
            // The line around it is drawn with the rest.
            let none = 0xffff_fffe_u32;
            set(DWMWA_BORDER_COLOR, (&raw const none).cast());
            let compositor = &paint.compositor;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = interop.CreateDesktopWindowTarget(window, true)?;
            let root = compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let page = compositor.CreateSpriteVisual()?;
            root.Children()?.InsertAtTop(&page)?;
            Ok(Self {
                window,
                _target: target,
                root,
                blur: None,
                back: Back::Nothing,
                page,
                surface: None,
                seen: None,
                fresh: None,
                goes: false,
                grows: None,
                room: [0.0; 4],
                holds: false,
                ends: false,
                opens: false,
                folds: None,
                origin: None,
                born: None,
                back_to: None,
                leaving: None,
                stands: 0,
                thick: None,
                sheet: Sheet::default(),
                at: [0.0; 2],
                scale: 1.0,
                over: None,
                lit: ([0.0; 4], Instant::now()),
                focus: None,
                keys: false,
                scroll: 0.0,
                wanted: 0.0,
                press: None,
                loose: String::new(),
                carries: false,
                mark: None,
                radius: ROUND,
                calm: false,
                simple: false,
                from: [0.0, 1.0],
                shown: false,
                quiet,
                framed: false,
                dirty: false,
                written_at: Instant::now(),
                shown_at: Instant::now(),
                shift: 0.0,
                line_way: None,
                followed: None,
            })
        }
    }

    /// One with a frame, of this size in the middle of the screen: Settings.
    pub(super) fn framed(paint: &Paint, title: &str, size: [f32; 2]) -> Result<Self> {
        let mut panel = Self::new(paint, false)?;
        unsafe {
            let window = panel.window;
            SetWindowLongPtrW(window, GWL_STYLE, WS_OVERLAPPEDWINDOW.0 as isize);
            // In the taskbar, and under who is over all.
            let how = WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW;
            SetWindowLongPtrW(window, GWL_EXSTYLE, how.0 as isize);
            let default = DWMWCP_DEFAULT;
            let set = |what, value: *const c_void| {
                let _ = DwmSetWindowAttribute(window, what, value, 4);
            };
            set(DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const default).cast());
            let line = 0xffff_ffff_u32;
            set(DWMWA_BORDER_COLOR, (&raw const line).cast());
            let moves = BOOL(0);
            set(DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const moves).cast());
            set(DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const moves).cast());
            let _ = SetWindowTextW(window, &HSTRING::from(title));
            if let Ok(icon) = LoadIconW(Some(GetModuleHandleW(None)?.into()), PCWSTR(32512 as _)) {
                for which in [ICON_BIG, ICON_SMALL] {
                    let (which, icon) = (WPARAM(which as usize), LPARAM(icon.0 as isize));
                    SendMessageW(window, WM_SETICON, Some(which), Some(icon));
                }
            }
            // On the screen the pointer is on.
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            let screen = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(screen, &mut info);
            let area = info.rcWork;
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let scale = x as f32 / 96.0 * READ_AT.load(Ordering::Relaxed) as f32 / 100.0;
            let room = [area.right - area.left, area.bottom - area.top];
            let w = ((size[0] * scale) as i32 + 16).min(room[0] - 24);
            let h = ((size[1] * scale) as i32 + 40).min(room[1] - 24);
            let from = [area.left + (room[0] - w) / 2, area.top + (room[1] - h) / 2];
            let how = SWP_NOACTIVATE | SWP_FRAMECHANGED;
            SetWindowPos(window, Some(HWND_NOTOPMOST), from[0], from[1], w, h, how)?;
        }
        panel.framed = true;
        panel.settle();
        Ok(panel)
    }

    /// Where the inside of its frame is now.
    fn settle(&mut self) {
        if !self.framed {
            return;
        }
        unsafe {
            let mut at = POINT::default();
            let _ = ClientToScreen(self.window, &mut at);
            self.at = [at.x as f32, at.y as f32];
            self.scale = scale_of(self.window);
        }
    }

    /// How big the inside of its frame is, in units. None while it is only in
    /// the taskbar.
    pub(super) fn inside(&mut self) -> Option<[f32; 2]> {
        self.settle();
        let mut area = RECT::default();
        unsafe { GetClientRect(self.window, &mut area) }.ok()?;
        let scale = self.scale.max(0.1);
        let there = area.right > 0 && area.bottom > 0;
        there.then_some([area.right as f32 / scale, area.bottom as f32 / scale])
    }

    /// Where its inside ends on the screen, in pixels, and its scale. Only as
    /// large as the screen: a smaller one can be moved.
    pub(super) fn ends(&self) -> Option<(f32, f32)> {
        if !unsafe { IsZoomed(self.window) }.as_bool() {
            return None;
        }
        let mut area = RECT::default();
        let mut corner = POINT::default();
        unsafe {
            GetClientRect(self.window, &mut area).ok()?;
            ClientToScreen(self.window, &mut corner).ok().ok()?;
        }
        Some(((corner.y + area.bottom) as f32, self.scale.max(0.1)))
    }

    /// The same, when that size was chosen: not a whole screen, nor none.
    pub(super) fn usual_size(&mut self) -> Option<[f32; 2]> {
        let (whole, away) = unsafe { (IsZoomed(self.window), IsIconic(self.window)) };
        if whole.as_bool() || away.as_bool() {
            return None;
        }
        self.inside()
    }

    /// Everything that is pressed is for a shortcut, or not any more.
    pub(super) fn listen(&self, on: bool) {
        LISTENS.set(on);
    }

    /// Bring it before the others.
    pub(super) fn bring(&self) {
        unsafe {
            if IsIconic(self.window).as_bool() {
                let _ = ShowWindow(self.window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.window);
        }
    }

    pub(super) fn window(&self) -> HWND {
        self.window
    }

    /// Its place on the screen, in pixels.
    pub(super) fn frame(&self) -> [f32; 4] {
        let [w, h] = self.sheet.size.map(|side| (side * self.scale).round());
        [self.at[0], self.at[1], w, h]
    }

    /// Show a sheet, its corner at a point of the screen. `keys`: it was called
    /// with the keyboard, and begins at its first cell.
    pub(super) fn show(
        &mut self,
        paint: &Paint,
        skin: &Skin,
        sheet: Sheet,
        at: [f32; 2],
        scale: f32,
        keys: bool,
    ) -> Result<()> {
        let again = self.shown;
        let same = again && self.sheet.title == sheet.title;
        let plain = self.framed || self.calm;
        // What is seen now, wherever it was going.
        // One that was being folded opens again from there.
        let folded = self.leaving.is_some() && self.folds.is_some();
        let there = !plain && (again || self.leaving.is_some()) && !folded;
        let there = (there && !self.simple).then(|| self.seen_body());
        let was_to = again.then(|| self.frame());
        let old: Vec<super::sheet::Cell> = match again && self.grows.is_some() {
            true => self.sheet.cells.clone(),
            false => Vec::new(),
        };
        let left = self.leaving.take().is_some();
        self.thick = None;
        if !same {
            (self.scroll, self.wanted) = (0.0, 0.0);
            self.focus = None;
        }
        self.over = None;
        self.loose.clear();
        let writing = again && self.writing();
        let field = self.sheet.field.take();
        // What is being pressed may have changed place or be gone.
        if let Some(at) = self.press.as_ref().and_then(|press| press.cell) {
            let same = match (self.sheet.cells.get(at), sheet.cells.get(at)) {
                (Some(old), Some(new)) => old.act == new.act && old.id == new.id,
                _ => false,
            };
            if !same {
                self.press = None;
            }
        }
        // The focus goes on with its cell, wherever it is now.
        if let Some(old) = self.focus.and_then(|at| self.sheet.cells.get(at)) {
            let is = |cell: &super::sheet::Cell| {
                cell.act == old.act && cell.id == old.id && cell.writes() == old.writes()
            };
            let near = self.focus.filter(|&at| {
                let new = sheet.cells.get(at);
                new.is_some_and(|new| is(new) || (new.name == old.name && new.stops()))
            });
            self.focus = near.or_else(|| sheet.cells.iter().position(is));
        }
        self.sheet = sheet;
        // The caret stays where it was.
        if let (Some(old), Some(new)) = (field, &mut self.sheet.field) {
            if old.real() == new.real() {
                *new = old;
            } else {
                self.end_letters();
            }
        }
        if writing {
            self.focus = None; // the field may be another cell now
        }
        self.wanted = self.wanted.min(self.sheet.beyond());
        self.scroll = self.scroll.min(self.sheet.beyond());
        self.focus = self
            .focus
            .filter(|&at| self.sheet.cells.get(at).is_some_and(|cell| cell.stops()));
        if self.framed {
            self.settle();
        } else {
            self.scale = scale;
            self.at = at.map(f32::round);
        }
        let to = self.frame();
        if self.simple {
            self.born = None;
            LAST.set(None);
        }
        if plain || (self.simple && again) {
            self.grows = None;
        } else if there.is_none() && self.born.is_none() && !Self::follows_another(self.quiet) {
            // All that it is comes at once, and grows out of what called it.
            self.grows = None;
            (self.ends, self.opens, self.stands) = (false, true, 0);
        } else if was_to == Some(to) {
            // The same body: what is in it may be other things.
            if let Some(grows) = &mut self.grows {
                grows.again(&old, &self.sheet.cells);
            }
        } else {
            let opens = there.is_none();
            let last = || LAST.take().map(|(body, _)| body);
            let from = there.or_else(|| self.born.take()).or_else(last);
            let from = from.unwrap_or_else(|| Body {
                at: to,
                round: self.radius * self.scale,
                ..Default::default()
            });
            // It goes nowhere while the one it comes out of is still seen.
            self.stands = if opens && !self.quiet { 3 } else { 0 };
            let round = [from.round, self.radius * self.scale];
            let has = self.cells_there();
            self.grows = Some(Grow::new((from.at, to), round, from.has, &has));
            self.ends = false;
        }
        self.born = None;
        self.keys = keys || (again && self.keys);
        if self.keys && self.focus.is_none() && !writing {
            self.focus = self.sheet.go(None, Way::First);
        }
        if self.focus.is_none() || writing {
            let field = |cell: &super::sheet::Cell| cell.writes();
            self.focus = self.sheet.cells.iter().position(field);
        }
        self.ground(paint, skin)?;
        self.dirty = true;
        if self.framed {
            if !again {
                let _ = unsafe { ShowWindow(self.window, SW_SHOWNORMAL) };
            }
        } else if again || left {
            // Moved now, it would be seen empty, or out of its place, until
            // what is new in it is painted.
            self.goes = true;
            self.holds = true;
        } else {
            self.unfolded();
            let first = if self.calm { 1.0 } else { 0.0 };
            let _ = self.root.SetOpacity(first);
            self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.shown = true;
        if again {
            self.look_under(); // the hand did not move, but what is under it may be new
        }
        if !again {
            self.press = None;
            self.shown_at = Instant::now();
            hands::done(self.window);
            if !self.quiet {
                let _ = unsafe { SetForegroundWindow(self.window) };
            }
        }
        Ok(())
    }

    /// Another one was shut just now, and this is it with other things in it.
    fn follows_another(quiet: bool) -> bool {
        let soon = |(_, at): &(Body, Instant)| at.elapsed() < NEXT;
        let any = LAST.with_borrow(|last| last.as_ref().is_some_and(soon));
        if !any {
            LAST.set(None);
        }
        any && !quiet
    }

    /// Where it opens from and goes back to, on the screen, and how small it
    /// is there.
    fn called_from(&self) -> ([f32; 2], f32) {
        let [x, y, w, h] = self.frame();
        let side = self.from;
        let near = [x + w * (side[0] + 1.0) / 2.0, y + h * (side[1] + 1.0) / 2.0];
        let [ox, oy] = self.origin.unwrap_or(near);
        let small = match self.origin {
            _ if self.simple => 1.0,
            Some(_) => grow::SMALL,
            None => grow::NEAR,
        };
        ([ox.clamp(x, x + w), oy.clamp(y, y + h)], small)
    }

    /// Windows moves it from here on, however busy this thread is.
    fn fold(
        &mut self,
        paint: &Paint,
        opens: bool,
        (at, small): ([f32; 2], f32),
        from: [f32; 2],
        waits: Duration,
    ) -> Result<()> {
        const PICTURES: usize = 16;
        let compositor = &paint.compositor;
        let long = if opens { grow::UNFOLDS } else { grow::FOLDS };
        // A fade is over sooner than a way.
        let long = if small < 1.0 { long } else { long * 0.5 };
        let long = Duration::from_secs_f32(long);
        let even = compositor.CreateLinearEasingFunction()?;
        let sizes = compositor.CreateVector3KeyFrameAnimation()?;
        let much = compositor.CreateScalarKeyFrameAnimation()?;
        for nth in 0..=PICTURES {
            let time = nth as f32 / PICTURES as f32;
            let [size, seen] = grow::fold(opens, from, small, time);
            let size = Vector3::new(size, size, 1.0);
            sizes.InsertKeyFrameWithEasingFunction(time, size, &even)?;
            much.InsertKeyFrameWithEasingFunction(time, seen, &even)?;
        }
        sizes.SetDuration(long.into())?;
        much.SetDuration(long.into())?;
        sizes.SetDelayTime(waits.into())?;
        much.SetDelayTime(waits.into())?;
        let [x, y, ..] = self.room;
        self.root
            .SetCenterPoint(Vector3::new(at[0] - x, at[1] - y, 0.0))?;
        self.root.SetScale(Vector3::new(from[0], from[0], 1.0))?;
        self.root.SetOpacity(from[1])?;
        self.shadow(false);
        self.root.StartAnimation(h!("Scale"), &sizes)?;
        self.root.StartAnimation(h!("Opacity"), &much)?;
        self.folds = Some(Fold {
            opens,
            from,
            small,
            since: Instant::now() + waits,
            long,
        });
        Ok(())
    }

    /// It is whole, and nothing of that is left.
    fn unfolded(&mut self) {
        if self.folds.take().is_none() {
            return;
        }
        let ended = || -> Result<()> {
            self.root.StopAnimation(h!("Scale"))?;
            self.root.StopAnimation(h!("Opacity"))?;
            self.root.SetScale(Vector3::new(1.0, 1.0, 1.0))?;
            self.root.SetOpacity(1.0)
        };
        if let Err(error) = ended() {
            log::debug!("panel: {error}");
        }
        self.shadow(true);
    }

    /// Windows' shadow is of the window, that is as large as it will be from
    /// the beginning: until it is, there would be a frame around nothing.
    fn shadow(&self, on: bool) {
        if self.framed || self.radius > ROUND {
            return;
        }
        let corners = if on { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
        let what = DWMWA_WINDOW_CORNER_PREFERENCE;
        let _ = unsafe { DwmSetWindowAttribute(self.window, what, (&raw const corners).cast(), 4) };
    }

    fn put(&mut self, how: SET_WINDOW_POS_FLAGS) {
        self.goes = false;
        self.room = self.space();
        if self.folds.is_some() {
            // It goes on around the same point of the screen.
            let (at, _) = self.called_from();
            let at = Vector3::new(at[0] - self.room[0], at[1] - self.room[1], 0.0);
            let _ = self.root.SetCenterPoint(at);
        }
        let [x, y, w, h] = self.room.map(|side| side as i32);
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how) };
    }

    /// What was painted is seen, and the window goes with it.
    fn arrive(&mut self) -> Result<()> {
        let [w, h] = self.surface.as_ref().map_or([0.0; 2], |(_, size)| *size);
        if let Some(brush) = self.fresh.take() {
            self.page.SetBrush(&brush)?;
            self.page.SetSize(Vector2::new(w, h))?;
            self.seen.clone_from(&self.surface);
        }
        self.glass(self.body_now(), self.space(), [w, h])?;
        if !self.framed && self.folds.is_none() && !self.opens {
            let there = self.grows.as_ref().map(Grow::there);
            self.root.SetOpacity(there.unwrap_or(1.0))?;
        }
        if self.goes {
            // Once shown it keeps its place: a menu or a name may be over it.
            self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER);
        }
        Ok(())
    }

    /// It was painted: now it is seen to open.
    fn unfold(&mut self, paint: &Paint) -> Result<()> {
        if !std::mem::take(&mut self.opens) {
            return Ok(());
        }
        let into = self.called_from();
        let from = self.folds.map_or([into.1, 0.0], |fold| fold.now());
        self.fold(paint, true, into, from, Duration::ZERO)
    }

    /// What is seen through it, in the shape of its body.
    fn glass(
        &self,
        (body, round): ([f32; 4], f32),
        room: [f32; 4],
        [w, h]: [f32; 2],
    ) -> Result<()> {
        if let Some((blur, shape)) = &self.blur {
            let [bw, bh] = [body[2], body[3]];
            let round = round.min(bh / 2.0).min(bw / 2.0);
            blur.SetSize(Vector2::new(w, h))?;
            shape.SetOffset(Vector2::new(body[0] - room[0], body[1] - room[1]))?;
            shape.SetSize(Vector2::new(bw, bh))?;
            shape.SetCornerRadius(Vector2::new(round, round))?;
        }
        Ok(())
    }

    /// The window goes to another place and size, and Windows moves it before
    /// it shows what is new in it: what there was hangs so from the window that
    /// it stays where it is on the screen.
    fn hangs(&self, is: [f32; 4]) -> Result<()> {
        let was = self.room;
        let part = |side: usize| {
            let more = is[side + 2] - was[side + 2];
            match more.abs() < 0.5 || self.framed || !self.shown {
                true => 0.0,
                false => (was[side] - is[side]) / more,
            }
        };
        let (x, y) = (part(0), part(1));
        self.root
            .SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))?;
        self.page.SetAnchorPoint(Vector2::new(x, y))?;
        self.page
            .SetRelativeOffsetAdjustment(Vector3::new(x, y, 0.0))?;
        if let Some((blur, _)) = &self.blur {
            blur.SetAnchorPoint(Vector2::new(x, y))?;
            blur.SetRelativeOffsetAdjustment(Vector3::new(x, y, 0.0))?;
        }
        Ok(())
    }

    /// What its window covers: all that it goes through while it grows.
    fn space(&self) -> [f32; 4] {
        match &self.grows {
            Some(grows) => grows.room(),
            None => self.frame(),
        }
    }
    fn body_now(&self) -> ([f32; 4], f32) {
        match &self.grows {
            Some(grows) => grows.body(),
            None => (self.frame(), self.radius * self.scale),
        }
    }
    /// Its cells that are seen, where they are on the screen.
    fn cells_there(&self) -> Vec<Was> {
        let ([x, y], scale) = (self.at, self.scale);
        let there = |cell: &super::sheet::Cell| {
            let [cx, cy, w, h] = self.sheet.seen(cell, self.scroll);
            [x + cx * scale, y + cy * scale, w * scale, h * scale]
        };
        let all = self.sheet.cells.iter();
        all.map(|cell| Was {
            cell: cell.clone(),
            at: there(cell),
            much: 1.0,
        })
        .collect()
    }
    /// How it is seen at this moment.
    pub(super) fn seen_body(&self) -> Body {
        let (at, round) = self.body_now();
        let mut has = self.cells_there();
        if let Some(grows) = &self.grows {
            for (nth, one) in has.iter_mut().enumerate() {
                let seen = grows.cell(nth, one.at);
                (one.at, one.much) = (seen.at, seen.much);
            }
        }
        // What is scrolled away is not seen to go anywhere.
        let [_, top, _, tall] = at;
        // Nor is what had not come yet.
        has.retain(|one| one.much > 0.02 && one.at[1] + one.at[3] > top && one.at[1] < top + tall);
        Body {
            at,
            round,
            has,
            melts: false,
        }
    }

    /// What it stands on, seen through it.
    fn behind(&mut self, paint: &Paint, back: Back) -> Result<()> {
        let compositor = &paint.compositor;
        #[cfg(debug_assertions)]
        if let Ok(mut stands) = super::paint::STANDS.lock() {
            let here = self.space();
            if *stands != here {
                *stands = here;
                self.back = Back::Nothing;
            }
        }
        if back != Back::Nothing && self.blur.is_none() {
            let blur = compositor.CreateSpriteVisual()?;
            let shape = compositor.CreateRoundedRectangleGeometry()?;
            blur.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
            self.root.Children()?.InsertAtBottom(&blur)?;
            self.blur = Some((blur, shape));
        }
        if let Some((blur, _)) = &self.blur {
            if back != Back::Nothing && self.back != back {
                blur.SetBrush(&paint.behind(back)?)?;
                self.back = back;
            }
            blur.SetIsVisible(back != Back::Nothing)?;
        }
        Ok(())
    }

    fn ground(&mut self, paint: &Paint, skin: &Skin) -> Result<()> {
        let compositor = &paint.compositor;
        let [_, _, w, h] = self.space();
        self.behind(paint, skin.back)?;
        if self.surface.as_ref().map(|(_, had)| *had) != Some([w, h]) {
            let surface = paint.surface([w, h])?;
            let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
            self.fresh = Some(brush);
            self.surface = Some((surface, [w, h]));
        }
        self.hangs(self.space())
    }

    /// It goes back into what it came from. What it was is over at once: only
    /// its picture is still there for a moment.
    pub(super) fn hide(&mut self) {
        if !self.shown {
            return;
        }
        let back = self.back_to.take().filter(|_| !self.simple);
        let dense = self.dense();
        let plain = self.framed || self.calm || self.seen.is_none() || self.opens;
        let now = (!plain).then(|| self.seen_body());
        self.shown = false;
        self.thick = Some(dense);
        self.press = None;
        self.focus = None;
        self.keys = false;
        hands::done(self.window);
        super::aloud::forget(self.window);
        let Some(now) = now else {
            return self.gone();
        };
        let Some(to) = back else {
            // Its picture is all that is left of it.
            self.sheet.cells.clear();
            if !self.quiet {
                LAST.set(Some((now, Instant::now())));
            }
            self.leaving = Some(if self.quiet { u8::MAX } else { 2 });
            LEAVES.set(true);
            return;
        };
        // What it goes back into says something too: that is there at the end.
        self.at = [to.at[0], to.at[1]];
        let size = [to.at[2], to.at[3]].map(|side| side / self.scale);
        let cells = to.has.iter().map(|one| {
            let mut cell = one.cell.clone();
            let [x, y, w, h] = one.at;
            let rel = [x - self.at[0], y - self.at[1], w, h];
            cell.at = rel.map(|side| side / self.scale);
            cell
        });
        self.sheet = Sheet {
            tint: self.sheet.tint,
            cells: cells.collect(),
            size,
            ..Default::default()
        };
        self.scroll = 0.0;
        let round = [now.round, to.round];
        if !self.quiet {
            LAST.set(Some((now.clone(), Instant::now())));
        }
        let mut grow = Grow::leaving((now.at, to.at), round, now.has, &to.has);
        grow.melts = to.melts;
        self.grows = Some(grow);
        // One that has the keyboard gives it back, and another is seen to go.
        self.leaving = Some(if self.quiet { u8::MAX } else { 2 });
        LEAVES.set(true);
    }

    /// Nothing of it is left.
    fn gone(&mut self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        self.sheet = Sheet::default();
        (self.grows, self.leaving, self.origin) = (None, None, None);
        // Nothing is kept for what is not seen.
        (self.surface, self.fresh, self.goes) = (None, None, false);
        (self.holds, self.ends, self.opens, self.seen) = (false, false, false, None);
        self.unfolded();
        let _ = self
            .page
            .SetBrush(None::<&windows::UI::Composition::CompositionBrush>);
    }

    /// What another one has to be seen to do for it.
    pub(super) fn leave(&self) -> Option<Leave> {
        // Another one took its place: it is not seen to go anywhere.
        let first = self.leaving == Some(2) && LAST.with_borrow(Option::is_some);
        if !first {
            return None;
        }
        let grow = self.grows.as_ref().filter(|grow| grow.leaves);
        let Some(grow) = grow.cloned() else {
            return self.still().map(Leave::Folds);
        };
        Some(Leave::Grows(Box::new(Going {
            grow,
            at: self.at,
            sheet: self.sheet.clone(),
            scale: self.scale,
            radius: self.radius,
            dense: self.dense(),
        })))
    }
    fn still(&self) -> Option<Still> {
        let (picture, size) = self.seen.clone()?;
        Some(Still {
            picture,
            size,
            room: self.room,
            body: self.body_now(),
            into: self.called_from(),
            from: self.folds.map_or([1.0, 1.0], |fold| fold.now()),
            scale: self.scale,
        })
    }

    /// As it is seen while it goes, for another one that takes its place now.
    pub(super) fn taken(&mut self) -> Option<Body> {
        self.leaving?;
        let mut body = self.seen_body();
        if self.folds.is_some() {
            // Hardly seen any more: the next one opens by itself.
            return None;
        }
        if let Some(grows) = &self.grows {
            body.has = grows.gone.clone();
            for was in &mut body.has {
                was.at = grows.going(was);
                was.much *= grows.over();
            }
        }
        // It is there, still, until the other one is.
        self.leaving = Some(2);
        Some(body)
    }

    /// It is the one that is seen to go, in the place of another.
    pub(super) fn go_for(&mut self, one: Leave, paint: &Paint, skin: &Skin) -> Result<()> {
        self.gone();
        self.leaving = Some(u8::MAX);
        match one {
            Leave::Folds(one) => {
                let [x, y, w, h] = one.room;
                (self.at, self.scale, self.room) = ([x, y], one.scale, one.room);
                self.radius = one.body.1 / one.scale;
                self.sheet.size = [w, h].map(|side| side / one.scale);
                let brush = paint
                    .compositor
                    .CreateSurfaceBrushWithSurface(&one.picture)?;
                self.page.SetBrush(&brush)?;
                self.page.SetSize(Vector2::new(one.size[0], one.size[1]))?;
                self.behind(paint, skin.back)?;
                self.hangs(one.room)?;
                self.glass(one.body, one.room, one.size)?;
                self.seen = Some((one.picture, one.size));
                self.fold(paint, false, one.into, one.from, HANDS_OVER)?;
                let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                let [x, y, w, h] = one.room.map(|side| side as i32);
                unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how)? };
            }
            Leave::Grows(one) => {
                let Going {
                    grow,
                    at,
                    sheet,
                    scale,
                    radius,
                    dense,
                } = *one;
                (self.scale, self.radius) = (scale, radius);
                (self.at, self.sheet) = (at, sheet);
                self.thick = Some(dense);
                self.grows = Some(grow);
                self.stands = 3;
                self.ground(paint, skin)?;
                self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        Ok(())
    }
    /// How much of the fill it has: more where there is much to read.
    fn dense(&self) -> f32 {
        let large = self.sheet.view[1] > 0.0 && self.sheet.size[0] > 400.0;
        self.thick.unwrap_or(if large { 0.86 } else { 0.93 })
    }

    pub(super) fn destroy(&self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }

    pub(super) fn touch(&mut self) {
        self.dirty = true;
    }

    /// The pointer, from its corner and in units.
    pub(super) fn pointer(&self) -> Option<[f32; 2]> {
        let [x, y] = super::acts::pointer_at()?;
        Some([
            (x as f32 - self.at[0]) / self.scale,
            (y as f32 - self.at[1]) / self.scale,
        ])
    }

    /// What is under the hand and shows no name of its own: the name, and the
    /// middle of its upper side on the screen.
    pub(super) fn nameless(&self) -> Option<(String, [f32; 2])> {
        let still = self.shown && self.press.is_none() && !self.carries;
        let cell = self.sheet.cells.get(self.over.filter(|_| still)?)?;
        if !cell.nameless() || cell.name.is_empty() {
            return None;
        }
        let [x, y, w, _] = self.sheet.seen(cell, self.scroll);
        let at = [
            self.at[0] + (x + w / 2.0) * self.scale,
            self.at[1] + (y - 4.0) * self.scale,
        ];
        Some((cell.name.clone(), at.map(f32::round)))
    }

    fn look_under(&mut self) {
        let over = self.pointer().and_then(|at| self.sheet.at(at, self.scroll));
        if over != self.over {
            self.over = over;
            self.dirty = true;
        }
        let at = over.and_then(|at| self.sheet.cells.get(at));
        let at = at.map_or([0.0; 4], |cell| cell.at);
        if at != self.lit.0 {
            self.lit = (at, Instant::now());
        }
        let writes = over.and_then(|at| self.sheet.cells.get(at));
        let writes = writes.is_some_and(super::sheet::Cell::writes);
        let own = self.window.0 as isize;
        if writes {
            WRITES.set(own);
        } else if WRITES.get() == own {
            WRITES.set(0);
        }
    }

    /// The bar of the page is under the pointer.
    fn on_bar(&self) -> bool {
        let [top, tall] = self.sheet.view;
        let there = |[x, y]: [f32; 2]| x >= self.sheet.size[0] - 12.0 && y >= top && y < top + tall;
        self.sheet.beyond() > 0.0 && self.pointer().is_some_and(there)
    }

    pub(super) fn go(&mut self, at: Option<usize>) {
        self.focus = at;
        self.keys = true;
        self.dirty = true;
        if let Some(at) = at {
            self.wanted = self.sheet.show(at, self.wanted);
        }
    }

    /// The keyboard goes to what is of this one, if it is here.
    pub(super) fn go_of(&mut self, id: &str) {
        let of = |cell: &super::sheet::Cell| cell.id == id && cell.stops();
        if let Some(at) = self.sheet.cells.iter().position(of) {
            let keys = self.keys;
            self.go(Some(at));
            self.keys = keys;
        }
    }
    pub(super) fn scroll_to(&mut self, wanted: f32) {
        self.wanted = wanted.clamp(0.0, self.sheet.beyond());
        self.dirty = true;
    }

    fn writing(&self) -> bool {
        let at = self.focus.and_then(|at| self.sheet.cells.get(at));
        self.sheet.field.is_some() && at.is_some_and(|cell| cell.writes())
    }

    /// Put the caret in the field, all of it chosen or not.
    pub(super) fn write_in(&mut self, all: bool) {
        let field = |cell: &super::sheet::Cell| cell.writes();
        self.focus = self.sheet.cells.iter().position(field);
        if let Some(field) = self.sheet.field.as_mut().filter(|_| all) {
            field.edit(Edit::All);
        }
        self.written_at = Instant::now();
        self.dirty = true;
    }

    /// What was done to it since the last time.
    pub(super) fn hear(&mut self, paint: &Paint) -> Vec<Used> {
        let mut used = Vec::new();
        self.settle();
        for hand in hands::done(self.window) {
            if !self.shown {
                break;
            }
            match hand {
                Hand::Moved if self.carries => used.push(Used::Carry),
                Hand::Up(_) if self.carries => {
                    self.carries = false;
                    used.push(Used::Drop);
                }
                Hand::Lost | Hand::Away if self.carries => {
                    self.carries = false;
                    used.push(Used::Lost);
                }
                Hand::Key(key, _) if self.carries => {
                    if key == VK_ESCAPE.0 {
                        self.carries = false;
                        used.push(Used::Lost);
                    }
                }
                Hand::Moved => {
                    self.look_under();
                    self.drag(paint, &mut used);
                }
                Hand::Left => {
                    if self.press.is_none() {
                        self.over = None;
                        self.dirty = true;
                    }
                }
                Hand::Down => {
                    self.look_under();
                    self.keys = false;
                    let bar = self.on_bar();
                    let cell = self.over.filter(|_| !bar);
                    let writing = cell.and_then(|at| self.sheet.cells.get(at));
                    let writing = writing.is_some_and(super::sheet::Cell::writes);
                    if writing {
                        self.focus = cell;
                        let at = self.letter_at(paint);
                        if let Some(field) = &mut self.sheet.field {
                            field.go(at, hands::held().shift);
                        }
                        self.written_at = Instant::now();
                    }
                    self.press = Some(Press {
                        cell,
                        from: super::acts::pointer_at().unwrap_or_default(),
                        writing,
                        page: self.scroll,
                        takes: match self.sheet.beyond() > 0.0 {
                            true if bar => Takes::Bar,
                            true if FINGER.get() && !writing => Takes::Maybe,
                            _ => Takes::Nothing,
                        },
                    });
                    self.dirty = true;
                    self.seek(&mut used);
                }
                Hand::Twice => {
                    let writing = self.press.as_ref().is_some_and(|press| press.writing);
                    if let Some(field) = self.sheet.field.as_mut().filter(|_| writing) {
                        field.choose_word();
                        // It stays chosen while the hand shakes.
                        self.press = None;
                        self.dirty = true;
                    }
                }
                Hand::Up(held) => {
                    self.look_under();
                    self.dirty = true;
                    let Some(press) = self.press.take() else {
                        continue;
                    };
                    if matches!(press.takes, Takes::Page | Takes::Bar) {
                        continue;
                    }
                    if press.cell.is_none() && self.over.is_none() {
                        used.push(Used::Blank);
                    }
                    // Taken somewhere, it is asked for where it is let go.
                    let slides = |at: &usize| self.slides(*at).is_some();
                    if let Some(at) = press.cell.filter(slides) {
                        used.extend(self.slides(at).map(|act| Used::Act(at, act, held)));
                    }
                    let same = press.cell.filter(|cell| self.over == Some(*cell));
                    if let Some(at) = same.filter(|_| !press.writing) {
                        self.use_cell(at, held, &mut used);
                    }
                }
                Hand::Lost => self.press = None,
                Hand::Menu => {
                    self.look_under();
                    let menu = self
                        .over
                        .and_then(|at| self.sheet.cells.get(at)?.menu.clone());
                    used.push(Used::Menu(menu));
                }
                Hand::Wheel(turned, held) if held.ctrl => used.push(Used::Zoom(turned)),
                Hand::Wheel(turned, _) => {
                    let page = (self.sheet.view[1] - 60.0).max(96.0);
                    let far = notch().map_or(page, |notch| notch * 96.0);
                    self.scroll_to(self.wanted + turned * far);
                }
                Hand::Letter(_) if LISTENS.get() && self.framed => {}
                Hand::Key(key, held) if LISTENS.get() && self.framed => {
                    used.push(Used::Key(key, held));
                }
                Hand::Letter(letter) => self.letter(letter, &mut used),
                Hand::Key(key, held) => self.key(key, held, &mut used),
                Hand::Use(at) => self.use_cell(at, Held::default(), &mut used),
                Hand::Focus(at) => self.go(Some(at)),
                Hand::Sized => used.push(Used::Sized),
                Hand::Shut => used.push(Used::Close),
                Hand::Away if self.quiet || self.keeps_front() => {}
                Hand::Away => used.push(Used::Away),
                _ => {}
            }
        }
        used
    }

    /// One that closed as this one opened tells Windows to go back to what was
    /// in front, and that can come late: it is not somebody who leaves.
    fn keeps_front(&self) -> bool {
        const LATE: Duration = Duration::from_millis(400);
        if self.framed || self.shown_at.elapsed() > LATE {
            return false;
        }
        let front = unsafe { GetForegroundWindow() };
        let mut name = [0u16; 16];
        let long = unsafe { GetClassNameW(front, &mut name) } as usize;
        let ours = name[..long].iter().copied().eq("BookiPanel".encode_utf16());
        if front != self.window && ours {
            return false; // a menu of its own, or Settings
        }
        front == self.window
            || unsafe { SetForegroundWindow(self.window) }.as_bool()
                && unsafe { GetForegroundWindow() } == self.window
    }

    fn use_cell(&self, at: usize, held: Held, used: &mut Vec<Used>) {
        if let Some(act) = self.sheet.cells.get(at).and_then(|cell| cell.act.clone()) {
            if !act.slides() {
                used.push(Used::Act(at, act, held));
            }
        }
    }

    /// How far along its bar the pointer is.
    pub(super) fn part(&self, at: usize) -> Option<f32> {
        let cell = self.sheet.cells.get(at)?;
        let [x, _, w, _] = self.sheet.seen(cell, self.scroll);
        Some(((self.pointer()?[0] - x) / w).clamp(0.0, 1.0))
    }

    /// What a cell that is dragged along does.
    fn slides(&self, at: usize) -> Option<Act> {
        self.sheet.cells.get(at)?.act.clone().filter(Act::slides)
    }

    fn seek(&self, used: &mut Vec<Used>) {
        let at = self.press.as_ref().and_then(|press| press.cell);
        let Some((at, act)) = at.and_then(|at| Some((at, self.slides(at)?))) else {
            return;
        };
        used.push(Used::Act(at, act, Held::default()));
    }

    fn drag(&mut self, paint: &Paint, used: &mut Vec<Used>) {
        let Some(press) = &self.press else { return };
        if press.writing {
            let at = self.letter_at(paint);
            if let Some(field) = &mut self.sheet.field {
                field.go(at, true);
            }
            self.dirty = true;
            return;
        }
        let Some([x, y]) = super::acts::pointer_at() else {
            return;
        };
        let down = (y - press.from[1]) as f32 / self.scale;
        let slides = press.cell.is_some_and(|at| self.slides(at).is_some());
        let (page, takes) = (press.page, press.takes);
        let to = match takes {
            Takes::Bar => {
                let [_, tall] = self.sheet.view;
                let long = (tall * tall / self.sheet.long).max(24.0);
                Some(page + down * self.sheet.beyond() / (tall - long).max(1.0))
            }
            Takes::Page => Some(page - down),
            Takes::Maybe if down.abs() > 8.0 && !slides => Some(page - down),
            _ => None,
        };
        if let Some(to) = to {
            if let Some(press) = self
                .press
                .as_mut()
                .filter(|press| press.takes == Takes::Maybe)
            {
                (press.takes, press.cell) = (Takes::Page, None);
            }
            self.scroll_to(to);
            self.scroll = self.wanted;
            self.over = None;
            return;
        }
        self.seek(used);
        let Some(press) = &self.press else { return };
        let far = f64::from(x - press.from[0]).hypot(f64::from(y - press.from[1]));
        let taken = press.cell.filter(|&at| {
            let Some(cell) = self.sheet.cells.get(at) else {
                return false;
            };
            !cell.id.is_empty() && !cell.act.as_ref().is_some_and(Act::slides)
        });
        if let Some(at) = taken.filter(|_| far > f64::from(8.0 * self.scale)) {
            self.press = None;
            self.over = None;
            self.carries = true;
            used.push(Used::Take(at));
        }
    }

    /// Which letter of the field the pointer is at.
    fn letter_at(&self, paint: &Paint) -> usize {
        let place = self.sheet.cells.iter().find(|cell| cell.writes());
        let (Some(field), Some(cell), Some([x, y])) = (&self.sheet.field, place, self.pointer())
        else {
            return 0;
        };
        if field.has_lines() {
            let [left, top, w, _] = self.sheet.seen(cell, self.scroll);
            let page = paint.page(&field.text(), NOTED, w - PAPER * 2.0);
            let at = [x - left - PAPER, y - top - PAPER];
            return page.map_or(0, |page| page.at(at));
        }
        let x = x - cell.at[0] - 10.0 + self.shift;
        let mut before = 0.0;
        for at in 1..=field.len() {
            let next = paint.wide(&field.up_to(at), WRITTEN);
            if x < (before + next) / 2.0 {
                return at - 1;
            }
            before = next;
        }
        field.len()
    }

    fn wrote(&mut self, changed: bool, used: &mut Vec<Used>) {
        self.written_at = Instant::now();
        self.dirty = true;
        if let Some(field) = self.sheet.field.as_ref().filter(|_| changed) {
            used.push(Used::Wrote(field.real()));
        }
    }

    fn letter(&mut self, letter: char, used: &mut Vec<Used>) {
        if letter.is_control() || !self.writing() {
            if letter.is_control() || (letter == ' ' && self.loose.is_empty()) {
                return;
            }
            if self.sheet.field.is_none() {
                // Several can come before there is where to write them.
                self.loose.push(letter);
                used.push(Used::Wrote(self.loose.clone()));
                return;
            }
            // Down in the results and typing again: on with what was written.
            self.write_in(false);
            self.keys = false;
        }
        let changed = self
            .sheet
            .field
            .as_mut()
            .is_some_and(|field| field.write(letter.encode_utf8(&mut [0; 4])));
        self.wrote(changed, used);
    }

    fn key(&mut self, key: u16, held: Held, used: &mut Vec<Used>) {
        let is = |code: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| key == code.0;
        if is(VK_ESCAPE) {
            used.push(Used::Close);
            return;
        }
        if self.writing() {
            let (word, select) = (held.ctrl, held.shift);
            let edit = match key {
                _ if is(VK_LEFT) => Some(Edit::Left { word, select }),
                _ if is(VK_RIGHT) => Some(Edit::Right { word, select }),
                _ if is(VK_HOME) => Some(Edit::Home { select }),
                _ if is(VK_END) => Some(Edit::End { select }),
                _ if is(VK_BACK) => Some(Edit::Back { word }),
                _ if is(VK_DELETE) => Some(Edit::Delete { word }),
                _ if is(VK_A) && held.ctrl && !held.alt => Some(Edit::All),
                _ => None,
            };
            if self.lines_key(key, held, used) {
                return;
            }
            if let (Some(edit), Some(field)) = (edit, &mut self.sheet.field) {
                let changed = field.edit(edit);
                self.wrote(changed, used);
                return;
            }
            if held.ctrl && !held.alt && (is(VK_C) || is(VK_X) || is(VK_V)) {
                self.clip(is(VK_X), is(VK_V), used);
                return;
            }
            if is(VK_RETURN) {
                used.push(Used::Entered(held));
                return;
            }
            if is(VK_SPACE) {
                return; // it comes as a letter
            }
        }
        let back = is(VK_BROWSER_BACK) || (held.alt && is(VK_LEFT));
        if self.framed && (back || (held.alt && (is(VK_UP) || is(VK_DOWN)))) {
            used.push(Used::Key(key, held));
            return;
        }
        let way = match key {
            _ if is(VK_UP) => Some(Way::Up),
            _ if is(VK_DOWN) => Some(Way::Down),
            _ if is(VK_LEFT) => Some(Way::Left),
            _ if is(VK_RIGHT) => Some(Way::Right),
            _ if is(VK_HOME) => Some(Way::First),
            _ if is(VK_END) => Some(Way::Last),
            _ if is(VK_TAB) && held.shift => Some(Way::Before),
            _ if is(VK_TAB) => Some(Way::Next),
            _ => None,
        };
        let here = self.focus;
        let slides = here.and_then(|at| Some((at, self.slides(at)?)));
        if let (Some((at, act)), Some(way @ (Way::Left | Way::Right))) = (slides, way) {
            let by = if way == Way::Left { -0.05 } else { 0.05 };
            used.push(Used::Nudge(at, act, by));
            return;
        }
        if way == Some(Way::Right) || way == Some(Way::Left) {
            // In a menu they go into another one, and back.
            let next = |cell: &super::sheet::Cell| match cell.look {
                Look::Row { next: true, .. } => Some(Way::Right),
                Look::Row {
                    glyph: "chevron-left",
                    ..
                } => Some(Way::Left),
                _ => None,
            };
            let goes = match way {
                Some(Way::Right) => here,
                _ => self
                    .sheet
                    .cells
                    .iter()
                    .position(|cell| next(cell) == Some(Way::Left)),
            };
            if let Some(at) = goes.filter(|&at| next(&self.sheet.cells[at]) == way) {
                self.use_cell(at, held, used);
                return;
            }
        }
        if let Some(way) = way {
            self.go(self.sheet.go(here, way));
        } else if is(VK_RETURN) || is(VK_SPACE) {
            if let Some(at) = here {
                self.use_cell(at, held, used);
            }
        } else if is(VK_APPS) || (is(VK_F10) && held.shift) {
            let menu = here.and_then(|at| self.sheet.cells.get(at)?.menu.clone());
            used.push(Used::Menu(menu));
        } else {
            used.push(Used::Key(key, held));
        }
    }

    /// The keys a text of several lines has for itself, and the way back.
    fn lines_key(&mut self, key: u16, held: Held, used: &mut Vec<Used>) -> bool {
        const Y: u16 = 0x59;
        const Z: u16 = 0x5a;
        let Some(field) = &mut self.sheet.field else {
            return false;
        };
        if held.ctrl && !held.alt && (key == Z || key == Y) {
            let changed = field.step(key == Z && !held.shift);
            self.wrote(changed, used);
            return true;
        }
        if !field.has_lines() {
            return false;
        }
        if key == VK_RETURN.0 && !held.ctrl {
            let changed = field.write("\n");
            self.wrote(changed, used);
            return true;
        }
        // To the line over or under, or to an end of this one.
        let way = [VK_UP.0, VK_DOWN.0, VK_HOME.0, VK_END.0];
        if !way.contains(&key) || (held.ctrl && (key == VK_HOME.0 || key == VK_END.0)) {
            return false;
        }
        self.line_way = Some((key, held.shift));
        self.written_at = Instant::now();
        self.dirty = true;
        true
    }

    /// Where the caret goes needs to know how the text was set.
    fn go_line(&mut self, paint: &Paint) {
        let Some((key, select)) = self.line_way.take() else {
            return;
        };
        let cell = self.sheet.cells.iter().find(|cell| cell.writes());
        let (Some(cell), Some(field)) = (cell, &mut self.sheet.field) else {
            return;
        };
        let wide = cell.at[2] - PAPER * 2.0;
        let Ok(page) = paint.page(&field.text(), NOTED, wide) else {
            return;
        };
        let [x, y, tall] = page.caret(field.caret());
        let middle = y + tall / 2.0;
        let to = match key {
            _ if key == VK_UP.0 && y < tall / 2.0 => 0,
            _ if key == VK_UP.0 => page.at([x, middle - tall]),
            _ if key == VK_DOWN.0 && y + tall * 1.5 > page.tall => field.len(),
            _ if key == VK_DOWN.0 => page.at([x, middle + tall]),
            _ if key == VK_HOME.0 => page.at([0.0, middle]),
            _ => page.at([wide, middle]),
        };
        field.go(to, select);
    }

    /// The line that is written in is always in sight.
    fn follow_caret(&mut self, paint: &Paint) {
        let cell = self.sheet.cells.iter().find(|cell| cell.writes());
        let (Some(cell), Some(field)) = (cell, &self.sheet.field) else {
            return;
        };
        let [top, tall] = self.sheet.view;
        if !field.has_lines() || cell.fixed || tall <= 0.0 {
            return;
        }
        let wide = cell.at[2] - PAPER * 2.0;
        let Ok(page) = paint.page(&field.text(), NOTED, wide) else {
            return;
        };
        let [_, y, high] = page.caret(field.caret());
        let from = cell.at[1] + PAPER + y - top;
        let to = from + high + PAPER;
        let wanted = self.wanted.min(from - PAPER).max(to - tall);
        self.wanted = wanted.clamp(0.0, self.sheet.beyond());
    }

    fn clip(&mut self, cut: bool, paste: bool, used: &mut Vec<Used>) {
        let Some(field) = &mut self.sheet.field else {
            return;
        };
        let changed = if paste {
            crate::win::clipboard_get_text().is_some_and(|text| field.write(&text))
        } else {
            let chosen = field.selected();
            if chosen.is_empty() {
                return;
            }
            crate::win::set_clipboard_text(&chosen);
            cut && field.edit(Edit::Back { word: false })
        };
        self.wrote(changed, used);
    }

    /// When it looks different by itself.
    pub(super) fn next(&self) -> Option<Instant> {
        if !self.shown || !self.writing() {
            return None;
        }
        let each = blink()?;
        let since = self.written_at.elapsed().as_millis() / each;
        let next = Duration::from_millis((each * (since + 1)) as u64);
        Some(self.written_at + next)
    }

    pub(super) fn waits_to_be_painted(&self) -> bool {
        self.shown && (self.dirty || self.scroll != self.wanted)
    }

    /// One frame. True when nothing moves any more.
    pub(super) fn step(&mut self, paint: &Paint, skin: &Skin, find: Find, dt: f32) -> bool {
        if let Some(left) = self.leaving {
            if left != u8::MAX {
                if left == 0 {
                    self.gone();
                    return true;
                }
                self.leaving = Some(left - 1);
                return false;
            }
            if self.grows.as_ref().is_none_or(|grows| !grows.leaves) {
                // One that says something goes by itself.
                if self.folds.is_none_or(|fold| fold.opens) {
                    let from = self.folds.map_or([1.0, 1.0], |fold| fold.now());
                    let into = self.called_from();
                    if self.fold(paint, false, into, from, Duration::ZERO).is_err() {
                        self.folds = None;
                    }
                }
                let done = self.folds.is_none_or(|fold| fold.done());
                if done {
                    self.gone();
                }
                return done;
            }
            if self.grows.as_ref().is_none_or(Grow::done) {
                self.gone();
                return true;
            }
            if self.room != self.space() {
                // It goes where its window does not reach yet.
                if let Err(error) = self.ground(paint, skin) {
                    log::debug!("panel: {error}");
                }
                self.goes = true;
            }
            let seen = self.paint(paint, skin, find).and_then(|()| self.arrive());
            if self.stands > 0 {
                self.stands -= 1;
            } else if let Some(grows) = &mut self.grows {
                grows.lives(dt.max(0.008));
            }
            if let Err(error) = seen {
                log::debug!("panel: {error}");
            }
            return false;
        }
        if !self.shown {
            return true;
        }
        if std::mem::take(&mut self.holds) {
            return false;
        }
        let mut growing = self.grows.is_some();
        if self.grows.as_ref().is_some_and(Grow::done) && !self.goes {
            let there = if std::mem::replace(&mut self.ends, true) {
                // There: the window is as large as it, and no more.
                self.ends = false;
                self.grows = None;
                self.goes = true;
                self.ground(paint, skin)
            } else {
                self.hangs(self.frame())
            };
            if let Err(error) = there {
                log::debug!("panel: {error}");
            }
            growing = true;
        }
        self.dirty |= growing;
        self.go_line(paint);
        if self.writing() && self.followed != Some(self.written_at) {
            self.followed = Some(self.written_at);
            self.follow_caret(paint);
        }
        if !self.opens && self.folds.is_some_and(|fold| fold.done()) {
            self.unfolded();
        }
        let mut rests = !growing && self.folds.is_none() && !self.opens;
        if self.scroll != self.wanted {
            let left = self.wanted - self.scroll;
            if left.abs() < 0.5 {
                self.scroll = self.wanted;
            } else {
                self.scroll += left * (1.0 - (-dt / 0.055).exp());
                rests = false;
            }
            self.look_under();
            self.dirty = true;
        }
        if self.writing() {
            self.dirty = true; // the caret
        }
        let lit = self.over.and_then(|at| self.sheet.cells.get(at));
        if lit.is_some_and(|cell| matches!(cell.look, Look::Scene(_))) && self.grown() < 1.0 {
            self.dirty = true; // it opens
            rests = false;
        }
        if std::mem::take(&mut self.dirty) {
            self.tell();
            if let Err(error) = self.paint(paint, skin, find) {
                log::debug!("panel: {error}");
            }
            if let Err(error) = self.arrive().and_then(|()| self.unfold(paint)) {
                log::debug!("panel: {error}");
            }
            if self.stands > 0 {
                // The one it comes out of is still under it.
                self.stands -= 1;
            } else if let Some(grows) = &mut self.grows {
                grows.lives(dt.max(0.008));
            }
        }
        rests
    }

    /// How far what the hand is on has opened (0–1).
    fn grown(&self) -> f32 {
        let part = self.lit.1.elapsed().as_secs_f32() / 0.28;
        if self.calm || part >= 1.0 {
            return 1.0;
        }
        1.0 - (1.0 - part).powi(3)
    }

    /// For who cannot see it.
    fn tell(&self) {
        use super::aloud::{Item, Scene, Whole};
        let place = |[x, y, w, h]: [f32; 4]| {
            let [left, top] = self.at;
            [
                left + x * self.scale,
                top + y * self.scale,
                w * self.scale,
                h * self.scale,
            ]
        };
        let sheet = &self.sheet;
        // Of a list that is shut, what it is comes before what it has.
        let told = |cell: &super::sheet::Cell| match cell.look {
            Look::Drop => (cell.detail.clone(), cell.name.clone()),
            _ => (cell.name.clone(), cell.detail.clone()),
        };
        let items = sheet.cells.iter().map(|cell| Item {
            name: told(cell).0,
            detail: told(cell).1,
            role: cell.role(),
            at: place(sheet.seen(cell, self.scroll)),
            on: cell.on.filter(|_| cell.act.is_some()),
            acts: cell.act.is_some(),
            text: match (&cell.look, &sheet.field) {
                (Look::Field | Look::Paper, Some(field)) => Some(field.text()),
                _ => None,
            },
        });
        let menu = |cell: &super::sheet::Cell| matches!(cell.look, Look::Row { .. });
        let whole = if self.framed {
            Whole::Panel
        } else if self.quiet {
            Whole::Notice
        } else if sheet.cells.iter().any(menu) {
            Whole::Menu
        } else {
            Whole::Panel
        };
        super::aloud::tell(
            self.window,
            Scene {
                name: sheet.title.clone(),
                whole,
                at: self.frame(),
                items: items.collect(),
                focus: self.focus,
            },
        );
    }

    fn paint(&mut self, paint: &Paint, skin: &Skin, find: Find) -> Result<()> {
        let Some((surface, _)) = &self.surface else {
            return Ok(());
        };
        let since = self.written_at.elapsed().as_millis();
        let caret = blink().is_none_or(|each| (since / each).is_multiple_of(2));
        if let (Some(field), Some(cell)) = (
            &self.sheet.field,
            self.sheet.cells.iter().find(|cell| cell.writes()),
        ) {
            // The caret is always in sight.
            let (at, room) = (paint.wide(&field.up_to_caret(), WRITTEN), cell.at[2] - 22.0);
            self.shift = self.shift.min(at).max(at - room).max(0.0);
        }
        let [w, h] = self.sheet.size;
        let sheet = &self.sheet;
        let (top, tall) = (sheet.view[0], sheet.view[1]);
        // Denser than the bar: it is read over whatever is behind.
        let fill = (
            skin.fill.0,
            skin.fill.1.max(match skin.back != Back::Nothing {
                // Glass is as thin as its words let it be.
                true if skin.finish == Finish::Polished => {
                    let read = 1.0 - (1.0 - skin.fill.1) * (1.0 - skin.under);
                    read.max(0.72).min(self.dense())
                }
                // The ink has taken the light away already; by day there may be a
                // dark window behind, and small grey words over it.
                true if skin.finish == Finish::Grain => {
                    let more = if skin.dark { 0.08 } else { 0.2 };
                    (skin.fill.1 + more).min(0.96)
                }
                true => self.dense(),
                false => 0.98,
            }),
        );
        if self.grows.is_some() {
            return self.paint_growing(paint, skin, find, (fill, caret));
        }
        let one = |pen: &super::paint::Pen, at: usize| -> Result<()> {
            let cell = &sheet.cells[at];
            let seen = sheet.seen(cell, self.scroll);
            let away = seen[1] + seen[3] + 20.0 < top || seen[1] > top + tall;
            if !cell.fixed && tall > 0.0 && away {
                return Ok(());
            }
            let here = self.focus == Some(at);
            let pressed = self.press.as_ref().and_then(|press| press.cell) == Some(at);
            let writes = cell.writes();
            let mood = Mood {
                skin,
                find,
                over: self.over == Some(at),
                pressed: pressed && self.over == Some(at),
                focus: here && (self.keys || writes),
                grow: match self.over == Some(at) {
                    true => self.grown(),
                    false if here && self.keys => 1.0,
                    false => 0.0,
                },
                field: sheet.field.as_ref().filter(|_| writes),
                hint: &sheet.hint,
                caret,
                shift: self.shift,
            };
            parts::cell(pen, cell, seen, &mood)
        };
        paint.draw(surface, self.scale, |pen| {
            let whole = [0.0, 0.0, w, h];
            let radius = if self.framed {
                0.0
            } else {
                self.radius.min(h / 2.0)
            };
            let round = Corner::Round(radius);
            if self.framed {
                // Windows' own Mica is behind, when there is.
                if skin.fill.1 > 0.0 {
                    pen.plate(whole, round, skin.fill)?;
                }
            } else {
                pen.plate(whole, round, fill)?;
            }
            if let Some(tint) = sheet.tint {
                // Its colour comes down from the top and fades.
                let rows = 50;
                for row in 0..rows {
                    let y = row as f32 * 3.0;
                    let part = 1.0 - row as f32 / rows as f32;
                    let up = (radius - y - 1.5).max(0.0);
                    let side = radius - (radius * radius - up * up).sqrt();
                    let strip = [side, y, w - side * 2.0, 3.0];
                    pen.plate(strip, Corner::Round(0.0), (tint, 0.3 * part))?;
                }
            }
            let edge = if skin.strong() { 1.0 } else { 0.1 };
            let glass = skin.finish == Finish::Polished;
            if glass && !self.framed {
                pen.polish(whole, radius, skin)?;
            } else if !self.framed {
                pen.line(whole, round, 1.0, (skin.ink, edge))?;
            }
            if !skin.dark && !skin.strong() && !self.framed && !glass {
                // The light falls on its edge.
                let inside = [1.0, 1.0, w - 2.0, h - 2.0];
                let round = Corner::Round((radius - 1.0).max(0.0));
                pen.line(inside, round, 1.0, ([255; 3], 0.55))?;
            }
            let scrolls = |at: &usize| !sheet.cells[*at].fixed;
            let all = 0..sheet.cells.len();
            if tall > 0.0 {
                pen.clipped([0.0, top, w, tall], |pen| {
                    all.clone().filter(scrolls).try_for_each(|at| one(pen, at))
                })?;
                if sheet.beyond() > 0.0 {
                    let part = tall / sheet.long;
                    let long = (tall * part).max(24.0);
                    let from = top + (tall - long) * (self.scroll / sheet.beyond());
                    let bar = [w - 5.0, from, 3.0, long];
                    pen.plate(bar, Corner::Round(1.5), (skin.ink, 0.32))?;
                }
            } else {
                all.clone()
                    .filter(scrolls)
                    .try_for_each(|at| one(pen, at))?;
            }
            all.filter(|at| !scrolls(at))
                .try_for_each(|at| one(pen, at))?;
            if let Some([x, y, w, h]) = self.mark {
                let at = [x, y - self.scroll, w, h];
                if w > 4.0 && h > 4.0 {
                    // With this one.
                    pen.plate(at, Corner::Round(8.0), (skin.mark, 0.2))?;
                    pen.line(at, Corner::Round(8.0), 2.0, (skin.mark, 1.0))?;
                } else {
                    pen.plate(at, Corner::Round(1.5), (skin.mark, 1.0))?;
                }
            }
            Ok(())
        })?;
        self.place_letters(paint);
        Ok(())
    }

    /// The body as it is now, and in it what goes, what stays and what comes.
    fn paint_growing(
        &self,
        paint: &Paint,
        skin: &Skin,
        find: Find,
        (fill, caret): (super::skin::Tint, bool),
    ) -> Result<()> {
        let (Some((surface, _)), Some(grows)) = (&self.surface, &self.grows) else {
            return Ok(());
        };
        let (space, scale) = (self.space(), self.scale);
        let here = |[x, y, w, h]: [f32; 4]| {
            [
                (x - space[0]) / scale,
                (y - space[1]) / scale,
                w / scale,
                h / scale,
            ]
        };
        let (body, round) = grows.body();
        let whole = here(body);
        let [x, y, w, h] = whole;
        let radius = (round / scale).min(h / 2.0).min(w / 2.0);
        let mood = |over: bool, focus: bool, writes: bool| Mood {
            skin,
            find,
            over,
            pressed: false,
            focus,
            grow: f32::from(u8::from(over || focus)),
            field: self.sheet.field.as_ref().filter(|_| writes),
            hint: &self.sheet.hint,
            caret,
            shift: self.shift,
        };
        let has = self.cells_there();
        let (top, tall) = (self.sheet.view[0], self.sheet.view[1]);
        let low = self.sheet.size[1] - top - tall;
        paint.draw(surface, scale, |pen| {
            let corner = Corner::Round(radius);
            pen.plate(whole, corner, fill)?;
            pen.inside(whole, corner, |pen| {
                if let Some(tint) = self.sheet.tint {
                    for row in 0..50 {
                        let strip = [x, y + row as f32 * 3.0, w, 3.0];
                        let part = 1.0 - row as f32 / 50.0;
                        pen.plate(strip, Corner::Round(0.0), (tint, 0.3 * part))?;
                    }
                }
                let over = grows.over();
                if over > 0.0 {
                    pen.seen_so(whole, over, |pen| {
                        for was in &grows.gone {
                            let at = here(grows.going(was));
                            let mood = mood(false, false, false);
                            pen.seen_so(whole, was.much, |pen| {
                                parts::cell(pen, &was.cell, at, &mood)
                            })?;
                        }
                        Ok(())
                    })?;
                }
                // What scrolls stays between what does not.
                let middle = match tall > 0.0 {
                    true => [x, y + top, w, (h - top - low).max(0.0)],
                    false => whole,
                };
                for fixed in [false, true] {
                    let part = |fresh: bool| {
                        let one = |pen: &super::paint::Pen| -> Result<()> {
                            for (nth, one) in has.iter().enumerate() {
                                let new = grows.was.get(nth).is_none_or(Option::is_none);
                                if one.cell.fixed != fixed || new != fresh {
                                    continue;
                                }
                                let seen = grows.cell(nth, one.at);
                                let at = here(seen.at);
                                if at[1] + at[3] < y || at[1] > y + h {
                                    continue;
                                }
                                let focus =
                                    self.focus == Some(nth) && (self.keys || one.cell.writes());
                                let writes = one.cell.writes();
                                let mood = mood(self.over == Some(nth), focus, writes);
                                let [x, y, w, h] = at;
                                let size = seen.size;
                                // What is new comes in all together.
                                let much = if fresh { 1.0 } else { seen.much };
                                pen.seen_so(whole, much, |pen| {
                                    if (size - 1.0).abs() < 0.02 {
                                        return parts::cell(pen, &one.cell, at, &mood);
                                    }
                                    pen.moved([x, y], size, |pen| {
                                        let at = [0.0, 0.0, w / size, h / size];
                                        parts::cell(pen, &one.cell, at, &mood)
                                    })
                                })?;
                            }
                            Ok(())
                        };
                        let clip = if fixed { whole } else { middle };
                        pen.clipped(clip, |pen| match fresh {
                            true => pen.seen_so(clip, grows.comes(), one),
                            false => one(pen),
                        })
                    };
                    part(false)?;
                    part(true)?;
                }
                Ok(())
            })?;
            let edge = if skin.strong() { 1.0 } else { 0.1 };
            if skin.finish == Finish::Polished {
                return pen.polish(whole, radius, skin);
            }
            pen.line(whole, corner, 1.0, (skin.ink, edge))?;
            if !skin.dark && !skin.strong() {
                let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
                let round = Corner::Round((radius - 1.0).max(0.0));
                pen.line(inside, round, 1.0, ([255; 3], 0.55))?;
            }
            Ok(())
        })
    }

    /// What is being put together was for another text: it is not brought here.
    fn end_letters(&self) {
        unsafe {
            let input = ImmGetContext(self.window);
            if !input.is_invalid() {
                let _ = ImmNotifyIME(input, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
                let _ = ImmReleaseContext(self.window, input);
            }
        }
    }

    /// Where the letters that are being put together go (Chinese, Japanese…).
    fn place_letters(&self, paint: &Paint) {
        let place = self.sheet.cells.iter().find(|cell| cell.writes());
        let (true, Some(field), Some(cell)) = (self.writing(), &self.sheet.field, place) else {
            return;
        };
        let [left, top, wide, _] = self.sheet.seen(cell, self.scroll);
        let at = if field.has_lines() {
            let page = paint.page(&field.text(), NOTED, wide - PAPER * 2.0);
            let [x, y, _] = page.map_or([0.0; 3], |page| page.caret(field.caret()));
            [left + PAPER + x, top + PAPER + y]
        } else {
            let before = paint.wide(&field.up_to_caret(), WRITTEN);
            [left + 10.0 - self.shift + before, top + 8.0]
        };
        let at = at.map(|side| (side * self.scale) as i32);
        unsafe {
            let input = ImmGetContext(self.window);
            if input.is_invalid() {
                return;
            }
            let form = COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: POINT { x: at[0], y: at[1] },
                ..Default::default()
            };
            let _ = ImmSetCompositionWindow(input, &form);
            // They are as big as the text they go into.
            let size = if field.has_lines() { NOTED } else { WRITTEN }.size;
            let mut face = LOGFONTW {
                lfHeight: -(size * self.scale) as i32,
                ..Default::default()
            };
            for (to, from) in face.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
                *to = from;
            }
            let _ = ImmSetCompositionFontW(input, &face);
            let _ = ImmReleaseContext(self.window, input);
        }
    }

    pub(super) fn raise(&self) {
        let how = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, how) };
    }
    pub(super) fn take_keyboard(&self) {
        let _ = unsafe { SetForegroundWindow(self.window) };
    }
    /// Where the cell with the keyboard is on the screen.
    pub(super) fn focus_place(&self) -> Option<[f32; 2]> {
        let cell = self.sheet.cells.get(self.focus?)?;
        let [x, y, w, h] = self.sheet.seen(cell, self.scroll);
        Some([
            self.at[0] + (x + w / 2.0) * self.scale,
            self.at[1] + (y + h / 2.0) * self.scale,
        ])
    }
    /// What has the keyboard, its place on the screen and its size.
    pub(super) fn place_of(&self, at: usize) -> Option<[f32; 4]> {
        let cell = self.sheet.cells.get(at)?;
        let [x, y, w, h] = self.sheet.seen(cell, self.scroll);
        let [left, top] = self.at;
        let k = self.scale;
        Some([left + x * k, top + y * k, w * k, h * k])
    }
    pub(super) fn has_keyboard(&self) -> bool {
        self.shown && unsafe { GetForegroundWindow() } == self.window
    }

    /// How round it is. Windows only knows its own way, with its shadow.
    pub(super) fn round(&mut self, radius: f32) {
        if self.radius != radius {
            self.radius = radius;
            // Windows casts the shadow of the small ones; a card has none.
            let corners = if radius > ROUND {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            };
            let _ = unsafe {
                DwmSetWindowAttribute(
                    self.window,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&raw const corners).cast(),
                    4,
                )
            };
        }
    }
    pub(super) fn pressed(&self) -> bool {
        self.press.is_some()
    }

    /// The pointer is on it.
    pub(super) fn over_it(&self) -> bool {
        let [w, h] = self.sheet.size;
        let inside = |[x, y]: [f32; 2]| x >= 0.0 && y >= 0.0 && x < w && y < h;
        self.shown && self.pointer().is_some_and(inside)
    }
    pub(super) fn by_keyboard(&self) -> bool {
        self.keys
    }

    /// What was taken is somebody else's now.
    pub(super) fn let_go(&mut self) {
        self.carries = false;
        self.press = None;
        let _ = unsafe { ReleaseCapture() };
        hands::done(self.window);
    }

    /// The pictures in sight.
    pub(super) fn pictures(&self) -> Vec<super::tiles::Picture> {
        let [top, tall] = self.sheet.view;
        let seen = |cell: &&super::sheet::Cell| {
            let [_, y, _, h] = self.sheet.seen(cell, self.scroll);
            cell.fixed || tall <= 0.0 || (y + h > top - 200.0 && y < top + tall + 200.0)
        };
        let seen = self.sheet.cells.iter().filter(seen);
        let gone = self.grows.iter().flat_map(|grows| &grows.gone);
        seen.chain(gone.map(|was| &was.cell))
            .flat_map(|cell| cell.pictures().into_iter().cloned())
            .collect()
    }

    /// Whether the end of what there is is near.
    pub(super) fn at_end(&self) -> bool {
        self.shown && self.sheet.beyond() - self.wanted < 160.0
    }

    pub(super) fn field(&mut self) -> Option<&mut Field> {
        self.dirty = true;
        self.sheet.field.as_mut()
    }
}
