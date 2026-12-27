//! A window that shows a sheet: a menu, a notice, a group, the launcher.
//! Windows gives it round corners and a shadow, and it closes when another
//! window is chosen, like Windows' own.
use super::draw::Find;
use super::field::{Edit, Field};
use super::hands::{self, Hand, Held};
use super::motion;
use super::paint::{Corner, Paint};
use super::parts::{self, Mood, NOTED, PAPER, WRITTEN};
use super::sheet::{Act, Comes, Joint, Look, Menu, Sheet, Side, Way};
use super::skin::{Back, Finish, Skin};
use super::walks::Walk;
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::core::{h, w, Interface, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND,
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
    GetWindowRect, IsIconic, IsZoomed, KillTimer, LoadCursorW, LoadIconW, RegisterClassW,
    SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, SystemParametersInfoW, CS_DBLCLKS, GWL_EXSTYLE, GWL_STYLE,
    HTCLIENT, HTTRANSPARENT, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW,
    IDC_IBEAM, MA_NOACTIVATE, MINMAXINFO, SET_WINDOW_POS_FLAGS, SPI_GETWHEELSCROLLLINES,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_RESTORE, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WA_INACTIVE,
    WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DPICHANGED, WM_ENTERSIZEMOVE,
    WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_TIMER,
    WM_XBUTTONUP, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_THICKFRAME,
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

/// The corner of what hangs from the bar: near the one of the bar itself.
pub(super) const ROUND: f32 = 18.0;

/// The card of the notch begins this many times smaller than what else opens
/// does (`motion::SHRINKS`): nearly as small as the notch.
const SPROUTS: f32 = 3.0;

/// How many pictures of the screen it takes Windows to show what it was told
/// of what is in a window; the window itself it moves at once.
const PICTURES: u8 = 3;
/// And how many more it is waited for when it has not said that it has.
const PATIENCE: u8 = 9;

/// The card is there enough for the notch under it to go.
const COVERS: Duration = Duration::from_millis(45);

/// It opens, or is shut, moved by Windows.
#[derive(Clone, Copy, Debug)]
struct Fold {
    opens: bool,
    from: [f32; 2],
    since: Instant,
    long: Duration,
}
impl Fold {
    fn now(&self) -> [f32; 2] {
        let gone = Instant::now().saturating_duration_since(self.since);
        let time = gone.as_secs_f32() / self.long.as_secs_f32();
        motion::fold(self.opens, self.from, time)
    }
    fn done(&self) -> bool {
        Instant::now().saturating_duration_since(self.since) >= self.long
    }
}
thread_local! {
    /// Something was shut, and the frames of its going are to be drawn.
    static LEAVES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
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
    /// Where its window is.
    room: [f32; 4],
    /// Windows has to know how what there is hangs from the window before that
    /// one moves: so many pictures of the screen go by first.
    waits: u8,
    /// Windows says itself when it has, where it can, and for how many pictures
    /// more it is waited for: a busy PC takes longer.
    taken: Option<(Box<dyn Fn() -> bool>, u8)>,
    /// All that is seen of it while it unfolds, or while it is made larger.
    window_shape: Option<CompositionRoundedRectangleGeometry>,
    /// It is made larger until then.
    widens: Option<Instant>,
    /// Larger than it was, which is seen once it is painted.
    grew: bool,
    /// It has less to show than it had: until it is seen to be smaller, its
    /// window is still this one.
    holds: Option<[f32; 4]>,
    /// From where to where it is seen to go inside its window, on the screen,
    /// and since when: what comes meanwhile goes on from there.
    sized: Option<([f32; 4], [f32; 4], Instant)>,
    /// Where it was seen when it was given something else to show.
    stood: [f32; 4],
    /// It is as small as it says and is painted so: its window goes after it,
    /// once Windows has taken that in.
    settles: bool,
    follows: Option<(Box<dyn Fn() -> bool>, u8)>,
    /// It goes from one page to another.
    walk: Option<Walk>,
    /// How far down it was when it was painted the last time.
    painted: f32,
    /// It was called, and nothing of it has been painted yet: another word of
    /// what it has changes nothing that is seen, and nothing is waited for.
    unseen: bool,
    /// The last time it was to be shut, it was with Escape and not with the
    /// cross of its window.
    pub escaped: bool,
    /// Windows has shown its window before.
    known: bool,
    /// The card of the notch has more to say: how large it was, next to how
    /// large it is now.
    swells: Option<f32>,
    /// How many more pictures it is painted and waits for Windows.
    laid: u8,
    /// It opens once it is painted.
    opens: bool,
    folds: Option<Fold>,
    /// It was shut and is still seen to go, by itself: another window in its
    /// place would be there a moment too late.
    leaving: bool,
    /// How dense it is, when it is the picture of another.
    thick: Option<f32>,
    pub sheet: Sheet,
    pub at: [f32; 2],
    scale: f32,
    pub over: Option<usize>,
    /// Where the cell under the hand is, and since when it is.
    lit: ([f32; 4], Instant),
    /// What was turned just now, and when.
    turned: Option<(Vec<super::turns::Turn>, Instant)>,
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
    pub from: [f32; 2],
    /// The point of the screen it comes out of; without one, its side by the bar.
    pub out_of: Option<[f32; 2]>,
    pub shown: bool,
    /// It does not take the keyboard: a notice.
    quiet: bool,
    /// It is the card of the notch, and comes out of it.
    pub(super) of_notch: bool,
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
thread_local! {
    /// The part of a window that is under another one, which is what is used
    /// there: both are of this thread.
    static HOLES: std::cell::RefCell<Vec<(isize, [i32; 4])>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
/// The timer of a window that is being moved.
const TURNS: usize = 7;

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let quiet = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0;
    let framed = GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0;
    match kind {
        WM_NCHITTEST if !framed => {
            let [px, py] = [l.0 as u16 as i16, (l.0 >> 16) as u16 as i16].map(i32::from);
            let inside = HOLES.with_borrow(|all| {
                all.iter().any(|(of, [x, y, w, h])| {
                    let here = px >= *x && px < x + w && py >= *y && py < y + h;
                    *of == window.0 as isize && here
                })
            });
            if inside {
                return LRESULT(HTTRANSPARENT as isize);
            }
            return DefWindowProcW(window, kind, w, l);
        }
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
            // Its corners and its edge are drawn with the rest: those of Windows
            // are smaller, and two of them were seen.
            let corners = DWMWCP_DONOTROUND;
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
                room: [0.0; 4],
                known: false,
                laid: 0,
                waits: 0,
                taken: None,
                unseen: false,
                escaped: false,
                window_shape: None,
                widens: None,
                grew: false,
                holds: None,
                sized: None,
                stood: [0.0; 4],
                settles: false,
                follows: None,
                walk: None,
                painted: 0.0,
                swells: None,
                opens: false,
                folds: None,
                leaving: false,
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
                turned: None,
                carries: false,
                mark: None,
                radius: ROUND,
                calm: false,
                from: [0.0, 1.0],
                out_of: None,
                shown: false,
                quiet,
                of_notch: false,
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
        if let Some(held) = self.holds {
            return held;
        }
        let [w, h] = self.sheet.size.map(|side| (side * self.scale).round());
        [self.at[0], self.at[1], w, h]
    }

    /// Where it is seen now: on its way to another size, not all its window.
    fn seen_at(&self) -> [f32; 4] {
        self.sized.map_or(self.room, |(from, to, since)| {
            let part = since.elapsed().as_secs_f32() / motion::WIDENS.as_secs_f32();
            motion::between(from, to, motion::spring(part.min(1.0)))
        })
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
        if !self.shown {
            // That it is not in front, told as it went, is of what it had
            // before: what comes now would go away with it.
            hands::done(self.window);
        }
        let unseen = std::mem::take(&mut self.unseen) && self.shown;
        // Another page of the same thing: it stays, and one is seen to go there.
        let alike = self.shown && self.sheet.place.alike(&sheet.place);
        let way = self.sheet.place.way(&sheet.place);
        let way = way.filter(|_| alike && !unseen && !self.calm && self.seen.is_some());
        let painted = self.painted;
        // The same page that says something else goes on from where it is seen.
        self.stood = self.seen_at();
        (self.settles, self.follows) = (false, None);
        if !alike {
            self.holds = None;
            self.whole();
            self.sized = None;
        } else if self.sheet.size != sheet.size {
            self.holds = None;
        }
        let again = self.shown;
        let same = again && self.sheet.title == sheet.title;
        let left = std::mem::take(&mut self.leaving);
        let was_place = (again || left).then_some(self.room);
        let titled = self.sheet.title == sheet.title;
        let says_the_same = super::turns::alike(&self.sheet.cells, &sheet.cells);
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
        // What is turned is seen to turn; a page that is another one is not.
        let turned = match again && !unseen && !self.calm && way.is_none() {
            true => super::turns::turns(&self.sheet.cells, &sheet.cells),
            false => Vec::new(),
        };
        if !turned.is_empty() {
            self.turned = Some((turned, Instant::now()));
        } else if self.sheet.cells.len() != sheet.cells.len() {
            self.turned = None;
        }
        let old = std::mem::replace(&mut self.sheet, sheet);
        if let Some(way) = way {
            self.walk = Some(Walk::new(old, painted, &self.sheet, way));
        } else if let Some(walk) = &mut self.walk {
            // It is still on its way, to a page that says something else now.
            match alike {
                true => walk.goes_to(&self.sheet),
                false => self.walk = None,
            }
        }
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
        if let (Some(was), None, true) = (was_place, self.holds, alike && !unseen) {
            let [_, _, w, h] = self.frame();
            let less = [was[2] - w, was[3] - h];
            let shrinks =
                less.iter().any(|less| *less > 3.0) && less.iter().all(|less| *less > -1.0);
            let still = self.folds.is_none() && !self.opens && self.seen.is_some();
            if shrinks && still && !self.calm && !self.framed && !self.of_notch {
                self.holds = Some(was);
            }
        }
        let to = self.frame();
        // Another thing, or the same one somewhere else: Windows moves its window
        // before what is in it, and it is not seen until both are there.
        let moved = was_place
            .is_some_and(|[x, y, w, h]| [w, h] == [to[2], to[3]] && [x, y] != [to[0], to[1]]);
        let another = !alike && (!titled || (moved && !says_the_same));
        self.grew = alike && !unseen && !self.calm && !self.framed && !self.of_notch;
        if !self.framed && (again || left) && another {
            self.unfolded();
            self.root.SetOpacity(0.0)?;
            self.opens = !self.calm;
        } else if !self.framed && !self.calm && !again {
            // All that it is comes at once.
            self.opens = true;
        }
        self.swells = was_place
            .filter(|_| self.of_notch && !self.calm && !self.opens)
            .map(|[_, _, w, h]| (w / to[2]).max(h / to[3]).max(0.6))
            .filter(|less| *less < 0.97);
        self.keys = keys || (again && self.keys);
        if self.keys && self.focus.is_none() && !writing {
            self.focus = self.sheet.go(None, Way::First);
        }
        if self.focus.is_none() || writing {
            let field = |cell: &super::sheet::Cell| cell.writes();
            self.focus = self.sheet.cells.iter().position(field);
        }
        let waited = self.waits;
        self.ground(paint, skin)?;
        if self.opens && !unseen && (again || left) {
            // What there was is put out, and Windows has to have seen to that
            // before its window goes to the other place: it would be seen there.
            self.waits = if waited > 0 { waited } else { PICTURES };
        }
        if self.waits > 0 {
            // It changes again and again: it is not put off for ever.
            let left = self.taken.take().filter(|_| waited > 0);
            let left = left.map_or(PATIENCE, |(_, left)| left);
            self.taken = paint.compositor.RequestCommitAsync().ok().map(|goes| {
                // 0: it has begun and has not ended.
                let done = move || goes.Status().map_or(true, |now| now.0 != 0);
                (Box::new(done) as Box<dyn Fn() -> bool>, left)
            });
        }
        self.dirty = true;
        if self.framed {
            if !again {
                let _ = unsafe { ShowWindow(self.window, SW_SHOWNORMAL) };
            }
        } else if unseen {
            self.unseen = true;
            self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW);
        } else if again || left {
            // Moved now, it would be seen empty, or out of its place, until
            // what is new in it is painted.
            self.goes = true;
        } else {
            self.unfolded();
            // Until it is painted, however it comes (`arrive`).
            let _ = self.root.SetOpacity(0.0);
            self.unseen = true;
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

    /// How far it is, in pixels, when it is not there yet: towards the side it
    /// was called from.
    fn called_from(&self) -> [f32; 2] {
        // The card of the notch grows where it is: it is the notch.
        if self.of_notch {
            return [0.0; 2];
        }
        let far = (motion::RISES * self.scale).round();
        self.from.map(|side| side * far)
    }

    /// It is seen enough for what is under it to go.
    pub(super) fn covers(&self) -> bool {
        let seen = |fold: Fold| fold.since.elapsed() >= COVERS;
        self.shown && !self.opens && self.laid == 0 && self.folds.is_none_or(seen)
    }

    /// The point it grows from, in its window: what was touched, or the middle
    /// of its side by the bar.
    fn comes_from(&self) -> Vector3 {
        let [x, y, w, h] = self.frame();
        let side = |from: f32, long: f32| long * (1.0 + from) / 2.0;
        let [mut px, mut py] = [side(self.from[0], w), side(self.from[1], h)];
        match (self.sheet.comes, self.out_of) {
            (Comes::Settles, _) => return Vector3::new(w / 2.0, h / 2.0, 0.0),
            // A menu, out of the very point.
            (Comes::Points, Some([at, down])) => {
                return Vector3::new((at - x).clamp(0.0, w), (down - y).clamp(0.0, h), 0.0)
            }
            _ => {}
        }
        if let Some([at, down]) = self.out_of {
            // Along the bar where it was touched; across it, the side by the bar.
            if self.from[0] == 0.0 {
                px = (at - x).clamp(0.0, w);
            }
            if self.from[1] == 0.0 {
                py = (down - y).clamp(0.0, h);
            }
        }
        Vector3::new(px, py, 0.0)
    }

    /// Windows moves it from here on, however busy this thread is.
    fn fold(&mut self, paint: &Paint, opens: bool, away: [f32; 2], from: [f32; 2]) -> Result<()> {
        const STEPS: usize = 16;
        let compositor = &paint.compositor;
        let long = if opens { motion::comes() } else { motion::GOES };
        let even = compositor.CreateLinearEasingFunction()?;
        let ways = compositor.CreateVector3KeyFrameAnimation()?;
        let sizes = compositor.CreateVector3KeyFrameAnimation()?;
        let much = compositor.CreateScalarKeyFrameAnimation()?;
        let comes = if self.of_notch {
            Comes::Rises
        } else {
            self.sheet.comes
        };
        let away = match comes {
            Comes::Rises => away,
            _ => [0.0; 2],
        };
        let shrinks = match comes {
            Comes::Rises => motion::SHRINKS,
            Comes::Points => motion::SHRINKS * 0.7,
            Comes::Settles => motion::SHRINKS * 0.35,
            Comes::Unfolds => 0.0,
        };
        let at = |far: f32| Vector3::new(away[0] * far, away[1] * far, 0.0);
        let size = |far: f32| {
            let side = 1.0 - shrinks * far;
            Vector3::new(side, side, 1.0)
        };
        if comes == Comes::Unfolds {
            let [_, _, w, h] = self.frame();
            let (bud, whole) = (self.bud(), [0.0, 0.0, w, h]);
            let steps = (0..=STEPS).map(|nth| {
                let time = nth as f32 / STEPS as f32;
                let [far, _] = motion::fold(opens, from, time);
                (time, motion::between(whole, bud, far))
            });
            self.widens = None;
            self.shapes(paint, long, steps)?;
        }
        for nth in 0..=STEPS {
            let time = nth as f32 / STEPS as f32;
            let [far, seen] = motion::fold(opens, from, time);
            ways.InsertKeyFrameWithEasingFunction(time, at(far), &even)?;
            sizes.InsertKeyFrameWithEasingFunction(time, size(far), &even)?;
            much.InsertKeyFrameWithEasingFunction(time, seen, &even)?;
        }
        for way in [&ways, &sizes] {
            way.SetDuration(long.into())?;
        }
        much.SetDuration(long.into())?;
        self.root.SetCenterPoint(self.comes_from())?;
        self.root.SetScale(size(from[0]))?;
        self.root.SetOffset(at(from[0]))?;
        self.root.SetOpacity(from[1])?;
        self.root.StartAnimation(h!("Offset"), &ways)?;
        self.root.StartAnimation(h!("Scale"), &sizes)?;
        self.root.StartAnimation(h!("Opacity"), &much)?;
        self.folds = Some(Fold {
            opens,
            from,
            since: Instant::now(),
            long,
        });
        Ok(())
    }

    /// Nothing of it is out of sight any more.
    fn whole(&mut self) {
        self.widens = None;
        let _ = self
            .root
            .SetClip(None::<&windows::UI::Composition::CompositionClip>);
        let _ = self.page.StopAnimation(h!("Offset"));
        let _ = self.page.SetOffset(Vector3::default());
    }

    /// What it has of the way from one shape to another inside its window, moved
    /// by Windows: only what is in that shape is seen.
    fn shapes(
        &mut self,
        paint: &Paint,
        long: Duration,
        steps: impl Iterator<Item = (f32, [f32; 4])>,
    ) -> Result<()> {
        let compositor = &paint.compositor;
        let shape = match &self.window_shape {
            Some(shape) => shape.clone(),
            None => compositor.CreateRoundedRectangleGeometry()?,
        };
        let even = compositor.CreateLinearEasingFunction()?;
        let places = compositor.CreateVector2KeyFrameAnimation()?;
        let sides = compositor.CreateVector2KeyFrameAnimation()?;
        for (nth, (time, [x, y, w, h])) in steps.enumerate() {
            let (place, side) = (Vector2::new(x, y), Vector2::new(w.max(1.0), h.max(1.0)));
            if nth == 0 {
                shape.StopAnimation(h!("Offset"))?;
                shape.StopAnimation(h!("Size"))?;
                shape.SetOffset(place)?;
                shape.SetSize(side)?;
            }
            places.InsertKeyFrameWithEasingFunction(time, place, &even)?;
            sides.InsertKeyFrameWithEasingFunction(time, side, &even)?;
        }
        let round = self.radius * self.scale;
        shape.SetCornerRadius(Vector2::new(round, round))?;
        places.SetDuration(long.into())?;
        sides.SetDuration(long.into())?;
        self.root
            .SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        shape.StartAnimation(h!("Offset"), &places)?;
        shape.StartAnimation(h!("Size"), &sides)?;
        self.window_shape = Some(shape);
        Ok(())
    }

    /// It has more to show than it had, or less: it is seen to go from one size
    /// to the other, and what it says goes with its upper corner.
    fn resize(&mut self, paint: &Paint, was: [f32; 4], is: [f32; 4]) -> Result<()> {
        const STEPS: usize = 10;
        let [x, y, w, h] = self.frame();
        let inside = |one: [f32; 4]| {
            let (left, top) = ((one[0] - x).clamp(0.0, w), (one[1] - y).clamp(0.0, h));
            [left, top, one[2].min(w), one[3].min(h)]
        };
        let (from, to) = (inside(was), inside(is));
        let stays = (0..4).all(|side| (from[side] - to[side]).abs() < 3.0);
        // In a larger window it has to be kept as small as it is.
        if stays && self.holds.is_none() {
            if self.sized.take().is_some() {
                self.whole();
            }
            return Ok(());
        }
        let steps = (0..=STEPS).map(|nth| {
            let time = nth as f32 / STEPS as f32;
            (time, motion::between(from, to, motion::spring(time)))
        });
        let compositor = &paint.compositor;
        let even = compositor.CreateLinearEasingFunction()?;
        let goes = compositor.CreateVector3KeyFrameAnimation()?;
        for (time, [left, top, ..]) in steps.clone() {
            goes.InsertKeyFrameWithEasingFunction(time, Vector3::new(left, top, 0.0), &even)?;
        }
        goes.SetDuration(motion::WIDENS.into())?;
        self.page.SetOffset(Vector3::new(from[0], from[1], 0.0))?;
        self.page.StartAnimation(h!("Offset"), &goes)?;
        self.shapes(paint, motion::WIDENS, steps)?;
        let now = Instant::now();
        self.widens = Some(now + motion::WIDENS);
        self.sized = Some((was, is, now));
        Ok(())
    }

    /// As much of it as there is over what was touched, in its window: where
    /// what unfolds begins.
    fn bud(&self) -> [f32; 4] {
        const ALONG: f32 = 64.0;
        const DEEP: f32 = 30.0;
        let [_, _, w, h] = self.frame();
        let at = self.comes_from();
        let (long, deep) = (ALONG * self.scale, DEEP * self.scale);
        let stands = self.from[0] != 0.0;
        let [bw, bh] = if stands { [deep, long] } else { [long, deep] };
        let (bw, bh) = (bw.min(w), bh.min(h));
        [
            (at.X - bw / 2.0).clamp(0.0, w - bw),
            (at.Y - bh / 2.0).clamp(0.0, h - bh),
            bw,
            bh,
        ]
    }

    /// It is whole, and nothing of that is left.
    fn unfolded(&mut self) {
        if self.folds.take().is_none() {
            return;
        }
        self.whole();
        let ended = || -> Result<()> {
            for what in [h!("Offset"), h!("Scale"), h!("Opacity")] {
                self.root.StopAnimation(what)?;
            }
            self.root.SetOffset(Vector3::default())?;
            self.root.SetScale(Vector3::new(1.0, 1.0, 1.0))?;
            self.root.SetOpacity(1.0)
        };
        if let Err(error) = ended() {
            log::debug!("panel: {error}");
        }
    }

    fn put(&mut self, how: SET_WINDOW_POS_FLAGS) {
        self.goes = false;
        self.room = self.frame();
        if self.holds.is_none() {
            self.sized = None;
        }
        let [x, y, w, h] = self.room.map(|side| side as i32);
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how) };
        // What it goes on under is what the hand finds there.
        let lap = match self.sheet.joint {
            Joint::Under(side, lap) => Some((side, (lap * self.scale) as i32)),
            _ => None,
        };
        let hole = lap.map(|(side, lap)| match side {
            Side::Top => [x, y, w, lap],
            _ => [x, y + h - lap, w, lap],
        });
        HOLES.with_borrow_mut(|all| {
            let own = self.window.0 as isize;
            all.retain(|(window, _)| *window != own);
            all.extend(hole.map(|hole| (own, hole)));
        });
    }

    /// What was painted is seen, and the window goes with it.
    fn arrive(&mut self, paint: &Paint) -> Result<()> {
        self.unseen = false;
        let [w, h] = self.surface.as_ref().map_or([0.0; 2], |(_, size)| *size);
        if let Some(brush) = self.fresh.take() {
            self.page.SetBrush(&brush)?;
            self.page.SetSize(Vector2::new(w, h))?;
            self.seen.clone_from(&self.surface);
        }
        self.glass([w, h])?;
        if let Some(less) = self.swells.take().filter(|_| !self.opens) {
            // From the size it had, all of it seen.
            let far = (1.0 - less) / motion::SHRINKS;
            self.fold(paint, true, [0.0; 2], [far, 1.0])?;
        }
        if !self.framed && self.folds.is_none() && !self.opens {
            self.root.SetOpacity(1.0)?;
        }
        if std::mem::take(&mut self.settles) {
            // It is seen as small as it is, in a window that is larger still.
            self.whole();
            self.goes = false;
            self.follows = paint.compositor.RequestCommitAsync().ok().map(|goes| {
                let done = move || goes.Status().map_or(true, |now| now.0 != 0);
                (Box::new(done) as Box<dyn Fn() -> bool>, PATIENCE)
            });
            if self.follows.is_none() {
                self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER);
            }
            return Ok(());
        }
        if self.goes {
            // Once shown it keeps its place: a menu or a name may be over it.
            self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER);
        }
        if std::mem::take(&mut self.grew) && self.folds.is_none() && !self.opens {
            let is = self.sheet.size.map(|side| (side * self.scale).round());
            let is = [self.at[0], self.at[1], is[0], is[1]];
            self.resize(paint, self.stood, is)?;
        }
        if self.holds.is_some() && self.widens.is_none() {
            // It is not seen to go: its window does not stay larger than it.
            self.widens = Some(Instant::now());
        }
        Ok(())
    }

    /// The first time, Windows takes some pictures to have a window with what is
    /// in it, and all of its opening was over before it was seen. So it is all
    /// there, not seen yet, and then it opens.
    fn lay(&mut self) -> Result<()> {
        if !self.opens || std::mem::replace(&mut self.known, true) {
            return Ok(());
        }
        self.laid = PICTURES;
        Ok(())
    }

    /// It was painted: now it is seen to open.
    fn unfold(&mut self, paint: &Paint) -> Result<()> {
        if !std::mem::take(&mut self.opens) {
            return Ok(());
        }
        let into = self.called_from();
        let begins = if self.of_notch { SPROUTS } else { 1.0 };
        let from = self.folds.map_or([begins, 0.0], |fold| fold.now());
        motion::clocked("opens");
        self.fold(paint, true, into, from)
    }

    /// What is seen through it, in the shape of its body.
    fn glass(&self, [w, h]: [f32; 2]) -> Result<()> {
        if let Some((blur, shape)) = &self.blur {
            let round = (self.radius * self.scale).min(h / 2.0).min(w / 2.0);
            blur.SetSize(Vector2::new(w, h))?;
            shape.SetOffset(Vector2::default())?;
            shape.SetSize(Vector2::new(w, h))?;
            shape.SetCornerRadius(Vector2::new(round, round))?;
        }
        Ok(())
    }

    /// The window goes to another place and size, and Windows moves it before
    /// it shows what is new in it: what there was hangs so from the window that
    /// it stays where it is on the screen.
    fn hangs(&mut self, is: [f32; 4]) -> Result<()> {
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
        // The window does not go before Windows has taken this in: some pictures,
        // and only if something is seen of it that would jump. One that nobody
        // has seen yet, or that keeps its size, waits for nothing.
        let grows = (0..2).any(|side| (is[side + 2] - was[side + 2]).abs() >= 0.5);
        let jumps = grows && self.shown && !self.framed && !self.settles && self.seen.is_some();
        self.waits = match (jumps, self.waits) {
            (false, _) => 0,
            (true, 0) => PICTURES,
            // It changes again and again: it is not put off for ever.
            (true, left) => left,
        };
        Ok(())
    }

    /// What it stands on, seen through it.
    fn behind(&mut self, paint: &Paint, back: Back) -> Result<()> {
        let compositor = &paint.compositor;
        #[cfg(debug_assertions)]
        if let Ok(mut stands) = super::paint::STANDS.lock() {
            let here = self.frame();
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
        let [_, _, w, h] = self.frame();
        // What is said is of its own colour, and nothing is seen through it.
        let back = match self.sheet.tone {
            Some(_) => Back::Nothing,
            None => skin.back,
        };
        self.behind(paint, back)?;
        if self.surface.as_ref().map(|(_, had)| *had) != Some([w, h]) {
            let surface = paint.surface([w, h])?;
            let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
            self.fresh = Some(brush);
            self.surface = Some((surface, [w, h]));
        }
        self.hangs(self.frame())
    }

    /// What it was is over at once: only its picture is still there for a moment.
    pub(super) fn hide(&mut self) {
        if !self.shown {
            return;
        }
        motion::told(|| format!("{:?} goes", self.sheet.title));
        let dense = self.dense();
        let plain = self.framed || self.calm || self.seen.is_none() || self.opens;
        let plain = plain || self.holds.is_some() || self.follows.is_some();
        self.shown = false;
        self.walk = None;
        self.thick = Some(dense);
        self.press = None;
        self.focus = None;
        self.keys = false;
        hands::done(self.window);
        super::aloud::forget(self.window);
        if plain {
            return self.gone();
        }
        // Its picture is all that is left of it.
        self.sheet.cells.clear();
        self.leaving = true;
        LEAVES.set(true);
    }

    /// Nothing of it is left.
    fn gone(&mut self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        hands::done(self.window);
        self.sheet = Sheet::default();
        self.leaving = false;
        // Nothing is kept for what is not seen.
        (self.surface, self.fresh, self.goes) = (None, None, false);
        (self.opens, self.seen) = (false, None);
        self.laid = 0;
        (self.waits, self.taken) = (0, None);
        self.unseen = false;
        (self.walk, self.grew) = (None, false);
        (self.holds, self.sized) = (None, None);
        (self.settles, self.follows) = (false, None);
        self.unfolded();
        self.whole();
        // It rests unseen. Windows shows a window at once, and what is said of
        // what is in it a moment later: the next thing to open would be seen
        // first as this one's glass, empty and of its size.
        if !self.framed {
            let _ = self.root.SetOpacity(0.0);
        }
        let _ = self
            .page
            .SetBrush(None::<&windows::UI::Composition::CompositionBrush>);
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

    /// What the pointer is on, though the hand was put down somewhere else:
    /// it is lit, and what it would do is told.
    pub(super) fn under(&mut self) -> Option<Act> {
        self.look_under();
        let cell = self.sheet.cells.get(self.over?)?;
        cell.act.clone().filter(|_| !cell.fixed)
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
    /// That far down, with no way to there.
    pub(super) fn stand_at(&mut self, down: f32) {
        self.scroll_to(down);
        self.scroll = self.wanted;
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
    /// The menu of what the keyboard is on.
    pub(super) fn focus_menu(&self) -> Option<super::sheet::Menu> {
        self.sheet.cells.get(self.focus?)?.menu.clone()
    }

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
                Hand::Shut => {
                    self.escaped = false;
                    used.push(Used::Close);
                }
                Hand::Away if self.quiet || self.keeps_front() => {}
                Hand::Away => {
                    motion::told(|| format!("{:?} is not in front", self.sheet.title));
                    used.push(Used::Away);
                }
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
            if self.sheet.letters {
                if let Some(at) = self.sheet.begins(self.focus, letter) {
                    self.keys = true;
                    self.go(Some(at));
                }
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
            self.escaped = true;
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
            crate::win::clipboard_paste().is_some_and(|text| field.write(&text))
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

    /// Windows has taken in what it was told, or has had time enough.
    fn was_taken(&mut self) -> bool {
        if let Some((taken, left)) = &mut self.taken {
            if *left > 0 && !taken() {
                *left -= 1;
                return false;
            }
        }
        self.taken = None;
        true
    }

    /// One frame. True when nothing moves any more.
    pub(super) fn step(&mut self, paint: &Paint, skin: &Skin, find: Find, dt: f32) -> bool {
        if self.leaving {
            if self.folds.is_none_or(|fold| fold.opens) {
                let from = self.folds.map_or([0.0, 1.0], |fold| fold.now());
                let into = self.called_from();
                if self.fold(paint, false, into, from).is_err() {
                    self.folds = None;
                }
            }
            let done = self.folds.is_none_or(|fold| fold.done());
            if done {
                self.gone();
            }
            return done;
        }
        if !self.shown {
            return true;
        }
        if let Some((taken, left)) = &mut self.follows {
            *left = left.saturating_sub(1);
            if *left == 0 || taken() {
                self.follows = None;
                self.put(SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER);
            }
        }
        if self.waits > 0 {
            self.waits -= 1;
            if self.waits == 0 && !self.was_taken() {
                self.waits = 1;
            }
            return false;
        }
        self.go_line(paint);
        if self.writing() && self.followed != Some(self.written_at) {
            self.followed = Some(self.written_at);
            self.follow_caret(paint);
        }
        if !self.opens && self.folds.is_some_and(|fold| fold.done()) {
            self.unfolded();
        }
        let mut rests = self.folds.is_none() && !self.opens;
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
        // Settings and her talk have a beat of their own.
        let waits = |cell: &super::sheet::Cell| cell.look == Look::Dots;
        if !self.framed && !self.calm && self.sheet.cells.iter().any(waits) {
            self.dirty = true;
            rests = false;
        }
        if self.walk.is_some() {
            // Once more when it is there, with nothing left of what there was.
            self.walk = self.walk.take().filter(|walk| !walk.over(Instant::now()));
            self.dirty = true;
            rests = false;
        }
        if self.widens.is_some_and(|until| Instant::now() >= until) {
            if self.holds.take().is_some() {
                self.widens = None;
                self.settles = true;
                if let Err(error) = self.ground(paint, skin) {
                    log::debug!("panel: {error}");
                }
                self.dirty = true;
            } else {
                self.whole();
                self.sized = None;
            }
        }
        rests &= self.widens.is_none() && self.follows.is_none();
        if let Some((_, since)) = &self.turned {
            // Once more when it is there.
            if since.elapsed() > motion::TURNS {
                self.turned = None;
            }
            self.dirty = true;
            rests = false;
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
            if self.opens {
                motion::clocked("painted");
            }
            if let Err(error) = self.arrive(paint).and_then(|()| self.lay()) {
                log::debug!("panel: {error}");
            }
        }
        if self.laid > 0 {
            self.laid -= 1;
            return false;
        }
        if let Err(error) = self.unfold(paint) {
            log::debug!("panel: {error}");
        }
        // What was just painted may have set something going: it is gone on with.
        rests &= self.widens.is_none() && self.follows.is_none();
        #[cfg(debug_assertions)]
        if rests && !self.dirty {
            self.fits();
        }
        rests
    }

    /// At rest its window is where it is, and no larger: what is over the edge
    /// of it takes the clicks of what is behind.
    #[cfg(debug_assertions)]
    fn fits(&self) {
        let is = self.sheet.size.map(|side| (side * self.scale).round());
        let over = [self.room[2] - is[0], self.room[3] - is[1]];
        if !self.framed && self.shown && over.iter().any(|over| over.abs() > 1.0) {
            let of = &self.sheet.title;
            log::warn!("panel: the window of {of:?} is {over:?} larger than it is");
        }
    }

    /// How far a cell is from what it was, and where what is chosen on a tray
    /// is meanwhile.
    fn turning(&self, at: usize) -> (f32, Option<[f32; 4]>) {
        use super::turns::Turn;
        let Some((turns, since)) = &self.turned else {
            return (1.0, None);
        };
        let part = motion::spring(since.elapsed().as_secs_f32() / motion::TURNS.as_secs_f32());
        for turn in turns {
            match *turn {
                Turn::Switch(cell) if cell == at => return (part, None),
                Turn::Slides { chosen, .. } if chosen == at && part < 1.0 => return (part, None),
                Turn::Slides { tray, chosen, from } if tray == at && part < 1.0 => {
                    let cells = &self.sheet.cells;
                    let (Some(tray), Some(to)) = (cells.get(tray), cells.get(chosen)) else {
                        continue;
                    };
                    let [x, y, w, h] = to.at;
                    let to = [x - tray.at[0], y - tray.at[1], w, h];
                    return (1.0, Some(motion::between(from, to, part)));
                }
                _ => {}
            }
        }
        (1.0, None)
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
        // While it is seen to be made smaller, what it stands on is as large.
        let [w, h] = match self.holds {
            Some([_, _, w, h]) => [w / self.scale, h / self.scale],
            None => self.sheet.size,
        };
        let sheet = &self.sheet;
        let (top, tall) = (sheet.view[0], sheet.view[1]);
        // Denser than the bar: it is read over whatever is behind.
        let fill = (
            skin.fill.0,
            skin.fill.1.max(match skin.back != Back::Nothing {
                // Glass is as thin as its words let it be.
                true if matches!(skin.finish, Finish::Polished | Finish::Dew(_)) => {
                    let least = if matches!(skin.finish, Finish::Dew(_)) {
                        0.54
                    } else {
                        0.84
                    };
                    let read = 1.0 - (1.0 - skin.fill.1) * (1.0 - skin.under);
                    read.max(least).min(self.dense())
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
            let (turn, slides) = self.turning(at);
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
                turn,
                slides,
                caret,
                shift: self.shift,
                nested: self.of_notch.then(|| {
                    let gap = cell.at[1].max(0.0);
                    let most = cell.at[2].min(cell.at[3]) / 2.0;
                    (self.radius - gap).max(5.0).min(most)
                }),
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
            // What it is one with has no corners of its own there.
            let far = radius * 2.0 + 2.0;
            let plate = match sheet.joint {
                Joint::Free => whole,
                Joint::Under(side, _) | Joint::Edge(side) => match side {
                    Side::Left => [-far, 0.0, w + far, h],
                    Side::Top => [0.0, -far, w, h + far],
                    Side::Right => [0.0, 0.0, w + far, h],
                    Side::Bottom => [0.0, 0.0, w, h + far],
                },
            };
            let fill = match sheet.tone.filter(|_| !skin.strong()) {
                Some(tone) => {
                    let part = if skin.dark { 0.27 } else { 0.2 };
                    (crate::colour::mix(skin.fill.0, tone, part), 1.0)
                }
                None => fill,
            };
            if self.framed {
                // Windows' own Mica is behind, when there is.
                if skin.fill.1 > 0.0 {
                    pen.plate(whole, round, skin.fill)?;
                }
            } else {
                pen.plate(plate, round, fill)?;
            }
            let steps = self.walk.as_ref().map(|walk| walk.now(Instant::now()));
            let (gone, much) = steps.map_or((0.0, 1.0), |[goes, comes]| (goes.1, comes.1));
            let was = self.walk.as_ref().and_then(|walk| walk.old.tint);
            let tints = match sheet.tint == was {
                true => [(None, 0.0), (sheet.tint, 1.0)],
                false => [(was, gone), (sheet.tint, much)],
            };
            for (tint, much) in tints {
                let Some(tint) = tint else { continue };
                // Its colour comes down from the top and fades.
                let rows = 50;
                for row in 0..rows {
                    let y = row as f32 * 3.0;
                    let part = 1.0 - row as f32 / rows as f32;
                    let up = (radius - y - 1.5).max(0.0);
                    let side = radius - (radius * radius - up * up).sqrt();
                    let strip = [side, y, w - side * 2.0, 3.0];
                    pen.plate(strip, Corner::Round(0.0), (tint, 0.3 * part * much))?;
                }
            }
            let edge = if skin.strong() { 1.0 } else { 0.1 };
            let glass = skin.finish == Finish::Polished && sheet.tone.is_none();
            if let Some(tone) = sheet.tone.filter(|_| !skin.strong()) {
                pen.line(plate, round, 1.0, (tone, 0.42))?;
            } else if let (Finish::Dew(foot), false, None) = (skin.finish, self.framed, sheet.tone)
            {
                pen.dew(whole, radius, foot, skin)?;
            } else if glass && !self.framed {
                pen.polish(whole, radius, skin)?;
            } else if !self.framed {
                pen.line(plate, round, 1.0, (skin.ink, edge))?;
            }
            let plain = !skin.dark && !skin.strong() && sheet.tone.is_none();
            if plain && !self.framed && !glass && !matches!(skin.finish, Finish::Dew(_)) {
                // The light falls on its edge.
                let inside = [1.0, 1.0, w - 2.0, h - 2.0];
                let round = Corner::Round((radius - 1.0).max(0.0));
                pen.line(inside, round, 1.0, ([255; 3], 0.55))?;
            }
            let scrolls = |at: &usize| !sheet.cells[*at].fixed;
            let all = 0..sheet.cells.len();
            if let Some(walk) = &self.walk {
                // What it stands on does not move, nor what both pages have.
                let around =
                    |pen: &super::paint::Pen, with: &dyn Fn(&super::paint::Pen) -> Result<()>| {
                        let room = if self.framed {
                            [w, h]
                        } else {
                            [w - 2.0, h - 2.0]
                        };
                        let edge = (w - room[0]) / 2.0;
                        pen.clipped([edge, edge, room[0], room[1]], |pen| with(pen))
                    };
                let [goes, comes] = walk.now(Instant::now());
                around(pen, &|pen| {
                    pen.seen_so(whole, goes.1, |pen| {
                        pen.moved(goes.0, 1.0, |pen| self.was(pen, walk, skin, find))
                    })?;
                    pen.seen_so(whole, comes.1, |pen| {
                        pen.moved(comes.0, 1.0, |pen| {
                            let moves = |at: &usize| !walk.stays[0][*at];
                            let rolls = all.clone().filter(scrolls).filter(moves);
                            let mut rolls = rolls;
                            let view = if tall > 0.0 {
                                [-w, top, w * 3.0, tall]
                            } else {
                                [-w, -h, w * 3.0, h * 3.0]
                            };
                            pen.clipped(view, |pen| rolls.try_for_each(|at| one(pen, at)))?;
                            let stuck = all.clone().filter(|at| !scrolls(at)).filter(moves);
                            let mut stuck = stuck;
                            stuck.try_for_each(|at| one(pen, at))
                        })
                    })?;
                    let mut still = all.clone().filter(|at| walk.stays[0][*at]);
                    still.try_for_each(|at| one(pen, at))
                })?;
                return Ok(());
            }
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
            if let Joint::Under(side, lap) = sheet.joint {
                let tall = lap * 4.0;
                let from = match side {
                    Side::Top => lap - tall,
                    _ => h - lap,
                };
                pen.bite([0.0, from, w, tall], lap)?;
            }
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
        self.painted = self.scroll;
        if let Some(walk) = &mut self.walk {
            walk.begins(Instant::now());
        }
        self.place_letters(paint);
        Ok(())
    }

    /// The page one comes from, as it was: nothing of it is touched any more.
    fn was(&self, pen: &super::paint::Pen, walk: &Walk, skin: &Skin, find: Find) -> Result<()> {
        let old = &walk.old;
        let [w, h] = old.size;
        let one = |at: usize| -> Result<()> {
            let cell = &old.cells[at];
            let seen = old.seen(cell, walk.scroll);
            let [top, tall] = old.view;
            let away = seen[1] + seen[3] + 20.0 < top || seen[1] > top + tall;
            if !cell.fixed && tall > 0.0 && away {
                return Ok(());
            }
            let mood = Mood {
                skin,
                find,
                over: false,
                pressed: false,
                focus: false,
                grow: 0.0,
                field: old.field.as_ref().filter(|_| cell.writes()),
                hint: &old.hint,
                turn: 1.0,
                slides: None,
                caret: false,
                shift: 0.0,
                nested: None,
            };
            parts::cell(pen, cell, seen, &mood)
        };
        let goes = |at: &usize| !walk.stays[1][*at];
        let all = (0..old.cells.len()).filter(goes);
        let (top, tall) = match old.view[1] > 0.0 {
            true => (old.view[0], old.view[1]),
            false => (-h, h * 3.0),
        };
        pen.clipped([-w, top, w * 3.0, tall], |pen| {
            let _ = pen;
            let mut rolls = all.clone().filter(|at| !old.cells[*at].fixed);
            rolls.try_for_each(one)
        })?;
        all.filter(|at| old.cells[*at].fixed).try_for_each(one)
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
    pub(super) fn is_front(&self) -> bool {
        unsafe { GetForegroundWindow() == self.window }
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

    /// Whether this place of the screen is over some of it.
    pub(super) fn is_under(&self, [x, y, w, h]: [f32; 4]) -> bool {
        let mut own = RECT::default();
        if unsafe { GetWindowRect(self.window, &mut own) }.is_err() {
            return false;
        }
        let [left, top] = [own.left as f32, own.top as f32];
        let [right, bottom] = [own.right as f32, own.bottom as f32];
        x < right && x + w > left && y < bottom && y + h > top
    }

    /// How round it is. Windows only knows its own way, with its shadow.
    pub(super) fn radius(&self) -> f32 {
        self.radius
    }
    pub(super) fn round(&mut self, radius: f32) {
        if self.radius != radius {
            self.radius = radius;
        }
    }
    pub(super) fn pressed(&self) -> bool {
        self.press.is_some()
    }

    /// The hand that presses it has gone somewhere, and does not only shake.
    pub(super) fn dragged(&self) -> bool {
        let from = self.press.as_ref().map(|press| press.from);
        let to = from.and_then(|from| Some((from, super::acts::pointer_at()?)));
        to.is_some_and(|(from, to)| {
            let far = f64::from(to[0] - from[0]).hypot(f64::from(to[1] - from[1]));
            far > f64::from(5.0 * self.scale)
        })
    }

    /// The pointer is on something that does something.
    pub(super) fn over_key(&self) -> bool {
        self.over.is_some()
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
        seen.flat_map(|cell| cell.pictures().into_iter().cloned())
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
