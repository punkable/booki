//! The bar on Windows. It lives on a thread of its own, so nothing the engine
//! is busy with can hold it up.
use super::acts::{self, Press};
use super::cards::{Media, Readings, Told, Weather};
use super::comings::Comings;
use super::desk::{Desk, Known};
use super::draw::{self, Look, ROOM};
use super::hands::Hands;
use super::hears::News;
use super::hint::Hint;
use super::layout::{self, layout, stand, Layout, Measures};
use super::notch::Notch;
use super::notes::Note;
use super::paint::Paint;
use super::pictures::Pictures;
use super::skin::{skin, Back, Finish, Skin, World};
use super::tiles::{pictures_of, tiles, Around, Face, Picture, Tile};
use super::wave::{Item, Manner, Pose, Wave};
use super::words::{words, Now};
use super::{cards, paint::Pixels, Call};
use crate::config::{self, Config};
use crate::{dock_window, native_text, win};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, Result, BOOL};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_HOSTBACKDROPBRUSH,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MsgWaitForMultipleObjectsEx,
    PeekMessageW, PostMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos,
    ShowWindow, TranslateMessage, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, MSG,
    MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_APP,
    WM_QUIT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    AnimationIterationBehavior, CompositionDrawingSurface, CompositionEasingFunction,
    CompositionRoundedRectangleGeometry, CompositionSurfaceBrush, ContainerVisual, SpriteVisual,
};
use windows_numerics::{Vector2, Vector3};

/// Where it is kept when the calendars are read again.
const AGENDA: &str = "calendars";

/// What the bar is told.
pub(crate) enum Tell {
    /// The settings, what is pinned or the screens are different.
    Settings,
    Said(News),
    Studio,
    Found(Picture, Option<Pixels>),
    /// The weather of a place, or that it could not be asked.
    Weather(String, std::result::Result<Weather, ()>),
    /// What the calendars have, and whether all of them could be read.
    Agenda(Vec<super::ics::Event>, bool),
    Call(Call),
    /// Something may have come over it.
    Raise,
    /// Files are being dragged over it.
    Files(Option<Vec<String>>),
    /// They were let go on it, or a link was.
    Dropped(Vec<String>, Option<String>),
    /// The program of this pin did not start.
    Failed(String, String),
    /// Say something beside the bar.
    Note(Box<Note>),
    /// What was done to the pins from elsewhere, and how they were.
    Changed(String, Vec<crate::config::PinnedApp>),
    Known(Known),
    /// Open Settings, at a page of it.
    Prefs(Option<String>),
    /// Have the Assistant think of the dock by herself; whether she does.
    Ponder(std::sync::mpsc::Sender<bool>),
    /// Captures of the screen see Booki, or not.
    Capture(bool),
    /// The display was turned off, or on.
    Display(bool),
    Quit,
}

static TELLS: Mutex<VecDeque<Tell>> = Mutex::new(VecDeque::new());
/// The bar's window; 0 while there is none.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static HINT: AtomicIsize = AtomicIsize::new(0);
static PILL: AtomicIsize = AtomicIsize::new(0);

pub(crate) fn tell(what: Tell) {
    let window = WINDOW.load(Ordering::Acquire);
    if window == 0 {
        return;
    }
    TELLS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(what);
    let window = HWND(window as *mut c_void);
    let _ = unsafe { PostMessageW(Some(window), WM_APP, WPARAM(0), LPARAM(0)) };
}

/// Whether the bar is there.
pub(crate) fn here() -> bool {
    WINDOW.load(Ordering::Acquire) != 0
}

/// The bar has a thread of its own, and there is nothing else that draws the
/// dock. So it does not give up: if it cannot go on it begins again, a little
/// later each time, and from the second on without the graphics card, which is
/// what fails. The program does not wait for it.
pub(crate) fn start() {
    let begun = std::thread::Builder::new()
        .name("booki-bar".into())
        .spawn(move || {
            let mut soft = super::guard::fragile();
            let mut wait = Duration::from_millis(300);
            loop {
                let since = Instant::now();
                let ended = live(soft);
                WINDOW.store(0, Ordering::Release);
                super::set_notch(0);
                match ended {
                    Ok(()) => return,
                    Err(error) => log::error!("The bar begins again: {error}"),
                }
                // One that lasted begins anew; one that did not, more slowly.
                if since.elapsed() > Duration::from_secs(60) {
                    wait = Duration::from_millis(300);
                } else {
                    soft = true;
                }
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(20));
            }
        });
    if let Err(error) = begun {
        log::error!("The bar has no thread: {error}");
    }
}

fn live(soft: bool) -> Result<()> {
    let queue = unsafe {
        // OLE too: files are dropped on it.
        OleInitialize(None)?;
        // The compositor needs one on its thread; the loop below pumps it.
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?
    };
    // As a card that brings Booki down (scripts/bar-windows.ps1).
    #[cfg(debug_assertions)]
    if !soft && std::env::var_os("BOOKI_BREAK").is_some() {
        std::process::abort();
    }
    let mut stage = Stage::new(queue, soft)?;
    WINDOW.store(stage.window.0 as isize, Ordering::Release);
    PILL.store(stage.notch.window().0 as isize, Ordering::Release);
    HINT.store(stage.hint.window().0 as isize, Ordering::Release);
    set_capture(config::snapshot().capture_visible);
    stage.refresh();
    stage.follow_settings();
    let after = crate::win::platform::open_for().as_millis();
    log::info!("bar: in sight {after} ms after Booki was opened");
    // Settings at one of its pages, to be looked at (scripts/bar-windows.ps1).
    #[cfg(debug_assertions)]
    if let Ok(page) = std::env::var("BOOKI_PREFS") {
        stage.open_prefs(Some(&page));
    }
    super::alone::begin();
    std::thread::spawn(super::begin::readings);
    let mut message = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&message);
                STAGE.set(&raw mut stage);
                DispatchMessageW(&message);
                STAGE.set(std::ptr::null_mut());
            }
        }
        if !stage.turn() {
            stage.close();
            return Ok(());
        }
        if super::panel::something_leaves() {
            stage.wake();
        }
        if stage.moves {
            stage.frame();
            // Until the next picture of the screen.
            let _ = unsafe { DwmFlush() };
        } else {
            let wait = stage.until_next().as_millis().min(60_000) as u32;
            unsafe { MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            stage.tick();
        }
    }
}

thread_local! {
    /// The stage, only while a message is given to its window: then nobody
    /// else is using it.
    static STAGE: Cell<*mut Stage> = const { Cell::new(std::ptr::null_mut()) };
}

/// Windows keeps the thread to itself while a window is moved or sized. Its
/// timer calls here, so the bar, the notch and Settings go on.
pub(super) fn turn_meanwhile() {
    let stage = STAGE.replace(std::ptr::null_mut());
    if stage.is_null() {
        return;
    }
    // SAFETY: it is only set around DispatchMessageW in `live`, which touches
    // nothing of it then, and it is taken out while it is used here.
    let one = unsafe { &mut *stage };
    if !one.turn() {
        // It has to end: the loop finds it out.
        tell(Tell::Quit);
    } else if one.moves {
        one.frame();
    } else {
        one.tick();
    }
    STAGE.set(stage);
}

unsafe extern "system" fn message(window: HWND, kind: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if kind == windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE
        && super::studio::panel()
        && WINDOW.load(Ordering::Acquire) == window.0 as isize
    {
        tell(Tell::Studio);
    }
    DefWindowProcW(window, kind, w, l)
}

pub(super) fn now() -> Now {
    let now = unsafe { GetLocalTime() };
    Now {
        year: now.wYear,
        month: now.wMonth as u8,
        day: now.wDay as u8,
        weekday: now.wDayOfWeek as u8,
        hour: now.wHour as u8,
        minute: now.wMinute as u8,
        second: now.wSecond as u8,
        ms: crate::clock::now_ms(),
    }
}

/// One tile on the screen. An icon has two pictures: as it is, and drawn for
/// the size it grows to, so it is sharp in both.
pub(super) struct Shown {
    pub tile: Tile,
    pub place: layout::Place,
    pub visual: SpriteVisual,
    /// How far it still is from its place, along the bar.
    pub shift: f32,
    /// How much of it was seen, at an end of a bar that does not fit.
    pub part: f32,
    /// How far its beginning is from its place, when that one is out of sight.
    pub slides: f32,
    /// What is seen of a long one there.
    window: Option<CompositionRoundedRectangleGeometry>,
    /// The bars that dance while it plays, moved by Windows.
    bars: RefCell<Option<Bars>>,
    faces: Vec<(f32, CompositionDrawingSurface, CompositionSurfaceBrush)>,
    face: usize,
}

impl Shown {
    /// Only this much of it is seen, from its beginning; None: all of it.
    fn cut(
        &mut self,
        paint: &Paint,
        cut: Option<f32>,
        [size, round]: [f32; 2],
        scale: f32,
    ) -> Result<()> {
        let Some(long) = cut else {
            return match self.window.take() {
                Some(_) => self.visual.SetClip(None),
                None => Ok(()),
            };
        };
        if self.window.is_none() {
            let shape = paint.compositor.CreateRoundedRectangleGeometry()?;
            let clip = paint.compositor.CreateGeometricClipWithGeometry(&shape)?;
            self.visual.SetClip(&clip)?;
            self.window = Some(shape);
        }
        let Some(shape) = &self.window else {
            return Ok(());
        };
        shape.SetOffset(Vector2::new(ROOM * scale, ROOM * scale))?;
        shape.SetSize(Vector2::new(long * scale, size * scale))?;
        shape.SetCornerRadius(Vector2::new(round * scale, round * scale))
    }
}

struct Bars {
    all: ContainerVisual,
    each: Vec<SpriteVisual>,
    /// What they were made for.
    is: [u32; 5],
}

struct Ground {
    blur: Option<(SpriteVisual, CompositionRoundedRectangleGeometry)>,
    /// What it is painted with now.
    back: Back,
    fill: SpriteVisual,
    surface: Option<(CompositionDrawingSurface, [f32; 2])>,
}

pub(super) struct Stage {
    pub(super) _queue: DispatcherQueueController,
    pub(super) paint: Paint,
    pub(super) window: HWND,
    _target: DesktopWindowTarget,
    pub(super) root: ContainerVisual,
    ground: Ground,
    pub(super) row: ContainerVisual,
    /// Out, in, and out when what arrives gives a little.
    pub(super) ease: [CompositionEasingFunction; 3],
    pub(super) cfg: Config,
    pub(super) world: World,
    pub(super) around: Around,
    /// The gap files would go in.
    pub(super) drop_gap: Option<usize>,
    pub(super) skin: Option<Skin>,
    pub(super) layout: Layout,
    pub(super) scale: f32,
    /// The scale of the screen it goes to.
    pub(super) scale_now: f32,
    /// The bar on the screen, in pixels.
    pub(super) bar: [f32; 4],
    /// Where the bar would go, while the hand has it.
    pub(super) goes: Option<super::moving::Goes>,
    /// The Assistant puts the dock right before the eyes, and until when a
    /// change is taken for hers.
    pub(super) spell: Option<super::magic::Spell>,
    pub(super) casts: Option<Instant>,
    /// When to look again whether the dock is still being changed.
    pub(super) looks_at: Option<Instant>,
    /// Where the bar was before the last change.
    pub(super) bar_was: [f32; 4],
    /// How far from its place it is, in pixels, over who dictates.
    lift: i32,
    /// It is on its way to another height.
    glides: bool,
    /// Where what moves the bar leaves it.
    based: std::cell::Cell<[f32; 2]>,
    /// One that was thrown off the dock: it is not seen back on it.
    pub(super) flung: Option<String>,
    /// The window's corner on the screen.
    pub(super) corner: [f32; 2],
    pub(super) shown: Vec<Shown>,
    pub(super) pictures: Pictures,
    pub(super) wave: Wave,
    /// The pointer is on it.
    pub(super) near: bool,
    pub(super) over: Option<usize>,
    pub(super) moves: bool,
    pub(super) last: Instant,
    pub(super) out: bool,
    pub(super) said_at: Now,
    /// When the weather of each place is worth asking again.
    pub(super) asked: HashMap<String, Instant>,
    /// The graphics card went away while drawing.
    pub(super) lost: Cell<bool>,
    pub(super) hands: Hands,
    pub(super) hint: Hint,
    pub(super) monitor: super::monitor::Monitor,
    pub(super) notch: Notch,
    pub(super) desk: Desk,
    pub(super) hint_at: Option<Instant>,
    /// Names come at once until then.
    pub(super) warm: Instant,
    pub(super) comings: Comings,
    pub(super) begun: bool,
    /// When it is out of sight, once it leaves.
    pub(super) leaves_at: Option<Instant>,
    /// When the notch it came out of is taken away.
    pub(super) notch_goes_at: Option<Instant>,
    /// When it is seen again, after its card.
    pub(super) uncover_at: Option<Instant>,
    /// When what was drawn and is not any more is given back.
    pub(super) trims_at: Option<Instant>,
    /// Where the open card goes: into the dock that comes out.
    pub(super) card_into: Option<[f32; 4]>,
    /// The bar is on its way until then.
    slides_until: std::cell::Cell<Option<Instant>>,
    /// The bar and the notch as one body, and when it is all one of them.
    pub(super) liquid: super::liquid::Liquid,
    pub(super) flows_until: Option<Instant>,
    pub(super) press: Option<Press>,
    /// What was asked for at an hour that has not come.
    pub(super) laters: Vec<super::wishes::Later>,
    /// Since when the pointer is on the tile it is on.
    pub(super) over_since: Instant,
    /// Where the hand was when it called the bar from the notch, and when.
    pub(super) called: Option<([i32; 2], Instant)>,
    /// The widget whose end the pointer is on.
    pub(super) end: Option<String>,
    /// What has the keyboard, and what had it.
    pub(super) focus: Option<usize>,
    pub(super) keyed: usize,
    /// The tile that something would go into.
    pub(super) target: Option<usize>,
    /// Files are over it.
    pub(super) dropping: bool,
    /// What they are.
    pub(super) load: super::pins::Load,
    /// The pin whose program was started, until it has a window.
    pub(super) starting: Option<(String, Instant)>,
    /// How far a bar that does not fit is scrolled, and where to.
    pub(super) scroll: f32,
    pub(super) scroll_wanted: f32,
    /// What is free of the screen.
    pub(super) area: [f32; 4],
    /// The battery was ending over a game.
    pub(super) low: bool,
    /// Something changed while a tile was being moved.
    stale: bool,
    /// How far the bar itself moved, when its tiles are to slide.
    pub(super) slides: Option<f32>,
    pub(super) dark: bool,
    turned_at: Instant,
}

/// Around the bar: for icons that grow, counts that stick out and the shadow.
pub(super) const AROUND: f32 = 34.0;
/// The window has more room than that: a tile can be taken out of the bar.
pub(super) const REACH: f32 = 170.0;

impl Stage {
    fn new(queue: DispatcherQueueController, soft: bool) -> Result<Self> {
        let paint = Paint::new(soft)?;
        let window = make_window()?;
        let compositor = &paint.compositor;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(window, true)? };
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let row = compositor.CreateContainerVisual()?;
        let fill = compositor.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&fill)?;
        root.Children()?.InsertAtTop(&row)?;
        let curve = |a: [f32; 2], b: [f32; 2]| -> Result<CompositionEasingFunction> {
            compositor
                .CreateCubicBezierEasingFunction(
                    Vector2::new(a[0], a[1]),
                    Vector2::new(b[0], b[1]),
                )?
                .cast()
        };
        let ease = [
            curve([0.12, 0.8], [0.2, 1.0])?,
            curve([0.4, 0.0], [0.9, 0.6])?,
            // It goes past its place by a twentieth, and is back.
            curve([0.22, 1.2], [0.36, 1.1])?,
        ];
        let hands = Hands::new(false)?;
        let notch = Notch::new(&paint)?;
        let hint = Hint::new(&paint)?;
        let pictures = Pictures::new(|picture, pixels| tell(Tell::Found(picture, pixels)));
        Ok(Self {
            _queue: queue,
            window,
            _target: target,
            root,
            ground: Ground {
                blur: None,
                back: Back::Nothing,
                fill,
                surface: None,
            },
            row,
            ease,
            paint,
            cfg: Config::default(),
            world: World::default(),
            around: Around {
                week_start: super::gauges::week_start(),
                ..Around::default()
            },
            drop_gap: None,
            skin: None,
            layout: layout(
                &[],
                Measures {
                    size: 48.0,
                    gap: 6.0,
                    compact: false,
                    vertical: false,
                    scrolls: false,
                },
                0.0,
                "center",
            ),
            scale: 1.0,
            scale_now: 1.0,
            bar: [0.0; 4],
            goes: None,
            spell: None,
            casts: None,
            looks_at: None,
            bar_was: [0.0; 4],
            lift: 0,
            glides: false,
            based: Default::default(),
            flung: None,
            corner: [0.0; 2],
            shown: Vec::new(),
            pictures,
            wave: Wave::new(Vec::new()),
            near: false,
            over: None,
            moves: false,
            last: Instant::now(),
            out: false,
            said_at: now(),
            asked: HashMap::new(),
            lost: Cell::new(false),
            hands,
            hint,
            monitor: Default::default(),
            notch,
            desk: Desk::default(),
            hint_at: None,
            warm: Instant::now(),
            comings: Comings::default(),
            begun: false,
            leaves_at: None,
            notch_goes_at: None,
            uncover_at: None,
            trims_at: None,
            card_into: None,
            slides_until: Default::default(),
            liquid: Default::default(),
            flows_until: None,
            press: None,
            over_since: Instant::now(),
            called: None,
            laters: crate::brain::read(|all| all.laters.clone()),
            end: None,
            focus: None,
            keyed: 0,
            target: None,
            dropping: false,
            load: super::pins::Load::default(),
            starting: None,
            scroll: 0.0,
            scroll_wanted: 0.0,
            area: [0.0; 4],
            low: false,
            stale: false,
            slides: None,
            dark: false,
            turned_at: Instant::now(),
        })
    }

    pub(super) fn vertical(&self) -> bool {
        matches!(self.cfg.edge.as_str(), "left" | "right")
    }

    /// False once the bar has to go.
    fn hear(&mut self, tells: VecDeque<Tell>) -> bool {
        let (mut again, mut settings) = (false, false);
        for tell in tells {
            match tell {
                Tell::Studio => {
                    self.monitor.due = None;
                    again = true;
                    if self.desk.prefs.is_some() {
                        self.show_prefs(None);
                    }
                }
                Tell::Settings => {
                    self.pictures.retry();
                    settings = true;
                }
                Tell::Said(news) => {
                    // The bars move by themselves: nothing is laid again.
                    again |= !matches!(news, News::Beat);
                    self.take(news);
                }
                Tell::Found(picture, pixels) => {
                    let mut used: HashSet<Picture> = self
                        .shown
                        .iter()
                        .flat_map(|shown| pictures_of(&shown.tile))
                        .collect();
                    self.desk_pictures(&mut used);
                    let found = pixels.is_some();
                    self.notch.touch();
                    self.desk.touch();
                    if let Some(open) = &mut self.desk.prefs {
                        open.panel.touch();
                    }
                    self.wake();
                    self.pictures.keep(picture.clone(), pixels, &used);
                    if self.desk.fly_waits.is_some() {
                        self.renew_flyout();
                    }
                    if found && used.contains(&picture) {
                        let touched: Vec<usize> = (0..self.shown.len())
                            .filter(|&at| pictures_of(&self.shown[at].tile).contains(&picture))
                            .collect();
                        for at in touched {
                            self.paint_tile(at);
                        }
                    }
                }
                Tell::Weather(place, now) => {
                    if now.is_err() {
                        // The network comes back sooner than the next reading.
                        let soon = Instant::now() + Duration::from_secs(60);
                        self.asked.insert(place.clone(), soon);
                    }
                    let known = &mut self.around.readings.weather;
                    // One reading that fails does not take away the last one.
                    if now.is_ok() || !matches!(known.get(&place), Some(Ok(_))) {
                        known.insert(place, now);
                        again = true;
                    }
                }
                Tell::Agenda(events, well) => {
                    if !well {
                        let soon = Instant::now() + Duration::from_secs(120);
                        self.asked.insert(AGENDA.into(), soon);
                    }
                    again |= self.around.readings.agenda != events;
                    self.around.readings.agenda = events;
                }
                Tell::Call(call) => self.called(call),
                Tell::Raise => {
                    if self.out && self.cfg.always_on_top {
                        self.settle_window();
                    }
                }
                Tell::Files(over) => self.files(over),
                Tell::Dropped(_, Some(url)) => self.linked(url),
                Tell::Dropped(paths, None) => self.dropped(paths),
                Tell::Failed(id, name) => {
                    self.starting = None;
                    let words = words(native_text::current());
                    let pin = super::pins::find(&self.cfg.pinned, &id);
                    let name = pin.map_or(name, |pin| super::tiles::name_of(pin, words));
                    self.say(Note::failed(words.with("launch.failed", "name", &name)));
                    again = true;
                }
                Tell::Capture(visible) => {
                    for panel in self.desk.all() {
                        win::set_capture_visible(panel.window().0 as isize, visible);
                    }
                }
                Tell::Display(on) => {
                    self.dark = !on;
                    self.follow_readings();
                }
                Tell::Note(note) => self.say(*note),
                Tell::Changed(said, before) => {
                    // Undo is for the pins as they are now.
                    self.refresh();
                    self.offer_back("pin", said, before);
                }
                Tell::Known(known) => self.known(known),
                Tell::Prefs(page) => self.open_prefs(page.as_deref()),
                Tell::Ponder(does) => drop(does.send(self.ponder())),
                Tell::Quit => return false,
            }
        }
        if settings {
            crate::host::follow_language();
            super::alone::explorer_menu();
            let was = (self.cfg.edge.clone(), self.cfg.notch_position.clone());
            self.refresh();
            self.follow_settings();
            let now = (&self.cfg.edge, &self.cfg.notch_position);
            if !was.0.is_empty() && self.begun && now != (&was.0, &was.1) {
                let next = self.comings.preview(Instant::now());
                self.follow(next);
                self.slide(true);
            }
        } else if again {
            self.refresh();
        }
        if settings || again {
            self.renew_flyout();
            self.renew_gauge();
            self.renew_menu();
            if self.desk.hunt.is_some() {
                self.look_for_hits();
            }
            // Windows' theme and text size among the rest: only what is
            // different is painted.
            self.renew_prefs();
        }
        true
    }

    fn take(&mut self, news: News) {
        let at = Instant::now();
        self.notch.touch();
        let seen: &mut Readings = &mut self.around.readings;
        let sight = &mut self.notch.sight;
        match news {
            News::Scene(scene) => {
                self.see_changes(at);
                let next = self.comings.look(scene, at);
                self.follow(next);
            }
            News::Still(still) => self.comings.still(still && self.cfg.capture_visible, at),
            News::Media(media) => {
                seen.media = media.filter(|media| !media.title.is_empty());
                seen.song_at = crate::clock::now_ms();
                sight.media(seen.media.clone(), at);
            }
            News::Place(place) => sight.place = place,
            News::Screen(screen) => sight.screen = screen,
            News::Near(near) => sight.near(near, at),
            News::Tray(files) => sight.tray = files,
            News::Download(goes) => {
                sight.download(&goes, at);
                // Booki's own is not something that was asked to be saved.
                if goes.id == crate::updates::JOB {
                    return;
                }
                self.desk.fetches.progress(&goes);
                let told = Told::download(&goes, words(native_text::current()));
                seen.told.insert("collector".into(), told);
            }
            News::Lights(name) => {
                seen.told.insert("lighting".into(), Told::says(&name));
            }
            News::Beat => {
                // With the dock away nobody sees them, and it is not heard.
                if self.out && !self.dark && self.beats() {
                    win::hear_beat(|| super::hear(News::Beat));
                }
            }
            News::Volume(level, muted) => {
                seen.volume = Some((level, muted));
                sight.volume(seen.volume, at);
            }
            News::Battery(now) => {
                seen.battery = Some(now);
                sight.battery(now, at);
                self.look_at_battery();
            }
            News::Quiet(on) => {
                seen.quiet = on;
                sight.quiet = on;
            }
            News::Trash(many) => self.around.trash = many,
            News::Load(load) => {
                self.desk.trace.add(&load);
                seen.past.push((load.of("cpu") / 100.0).clamp(0.0, 1.0));
                let old = seen.past.len().saturating_sub(40);
                seen.past.drain(..old);
                seen.load = Some(load);
            }
            News::Devices(all) => {
                let news = self.desk.devices.news(&all, words(native_text::current()));
                seen.devices = Some(all);
                for note in news {
                    self.say(note);
                }
            }
            News::Coding(coding) => seen.coding = coding,
            News::Agent(agent) => {
                let works = agent.as_ref().map(|one| (one.state.clone(), one.since));
                seen.works = works.unwrap_or_default();
                sight.agents = agent.into_iter().collect();
            }
            News::Updates(None) => seen.updates = Some(None),
            // The one that is made now is told by itself.
            News::Updates(Some(_)) if !self.desk.fresh.queue.is_empty() => {}
            News::Updates(Some(all)) => self.know_updates(Ok(all)),
            News::Copied(copied) => {
                seen.copied = copied;
                self.read_clips();
            }
            News::Wifi(wifi) => seen.wifi = Some(wifi),
            News::Bluetooth(on) => seen.bluetooth = Some(on),
            News::Mail(mail) => seen.mail = Some(mail),
            News::Chats(chats) => seen.chats = Some(chats),
            News::Open(open) => self.around.open = open,
            News::Attention(windows) => self.around.attention = windows,
            News::Unread(counts) => self.around.unread = counts,
            News::Guess(guess) => self.around.guess = guess,
            News::Capture(used) => sight.capture(&used, at),
            News::Dictation(is) => self.around.dictation = is,
            News::World(world) => {
                self.world = *world;
                self.world.animates = self.world.animations;
                self.world.follow(self.cfg.animations);
                super::motion::gives(self.cfg.springs);
                self.hint.calm = !self.world.animations;
                super::panel::read_at(self.world.text_scale);
            }
        }
    }

    /// The screen the dock is on: what is free of it, in pixels, and its scale.
    fn screen(&mut self) -> Option<([f32; 4], f32)> {
        let monitor = self
            .monitor
            .destination()
            .or_else(dock_window::pick_monitor)?;
        let (at, size) = (monitor.position(), monitor.size());
        let middle = (at.x + size.width as i32 / 2, at.y + size.height as i32 / 2);
        let (x, y, w, h) = win::work_area_ex(middle.0, middle.1, self.cfg.taskbar_follow)
            .unwrap_or((at.x, at.y, size.width as i32, size.height as i32));
        Some((
            [x as f32, y as f32, w as f32, h as f32],
            monitor.scale_factor() as f32,
        ))
    }

    /// Where tiles of these lengths go.
    pub(super) fn arrange(&self, lengths: &[layout::Length]) -> Layout {
        let vertical = self.vertical();
        let measures = Measures {
            size: self.cfg.icon_size as f32,
            gap: self.cfg.spacing as f32,
            compact: self.cfg.compact,
            vertical,
            scrolls: self.cfg.overflow_mode == "scroll",
        };
        let room = if vertical { self.area[3] } else { self.area[2] };
        let slot = &self.cfg.notch_position;
        layout(lengths, measures, room / self.scale_now, slot)
    }

    /// Everything again, touching only what is different.
    pub(super) fn refresh(&mut self) {
        if self.dragged().is_some() {
            self.stale = true;
            return;
        }
        self.stale = false;
        let next = config::snapshot().as_ref().clone();
        if crate::pulse::AVAILABLE
            && (!next.media_tools.pulse
                || self.cfg.media_tools.pulse_input != next.media_tools.pulse_input
                || self.cfg.media_tools.pulse_denoise != next.media_tools.pulse_denoise)
        {
            crate::pulse::STOP.store(true, std::sync::atomic::Ordering::Release);
        }
        self.cfg = next;
        self.world.follow(self.cfg.animations);
        self.hint.calm = !self.world.animations;
        self.notch.sight.follow(&self.cfg);
        self.notch.touch();
        let Some((area, scale)) = self.screen() else {
            return;
        };
        self.said_at = now();
        let language = words(native_text::current());
        let (live, pins) = (&self.cfg.notch_live, &self.cfg.pinned);
        let seen = &self.around.readings;
        self.notch.sight.rest = super::rests::rest(live, pins, seen, &self.said_at, language);
        let mut tiles = tiles(&self.cfg, &self.around, self.said_at, language);
        super::studio::controls(
            &mut tiles,
            language,
            &self.cfg.media_tools,
            self.monitor.location,
        );
        self.area = area;
        self.scale_now = scale;
        let lengths: Vec<_> = tiles.iter().map(|tile| tile.length).collect();
        let layout = self.arrange(&lengths);
        let slot = self.cfg.notch_position.clone();
        let gap = self.cfg.edge_gap.min(96) as f32 * scale;
        let length = [layout.shown, layout.depth].map(|units| units * scale);
        let home = stand(area, &self.cfg.edge, &slot, length, gap);
        let [x, y, w, h] = home.map(|side| side as i32);
        crate::make_room::set_home((x, y, x + w, y + h));
        // It does not run from the hand, nor from what is open beside it.
        let used = self.out && (self.near || self.press.is_some() || self.desk.open());
        let lift = if used {
            self.lift
        } else {
            crate::make_room::lift()
        };
        let lifted = std::mem::replace(&mut self.lift, lift);
        let (dx, dy) = crate::make_room::inward(&self.cfg.edge, lift);
        let bar = [home[0] + dx as f32, home[1] + dy as f32, home[2], home[3]];
        self.world.host_blur = crate::win::platform::host_blur();
        let skin = skin(&self.cfg, &self.world, u32::from(self.said_at.hour));

        let anew = self.skin.as_ref() != Some(&skin)
            || self.scale != scale
            || self.layout.size != layout.size
            || self.layout.depth != layout.depth;
        let moved = self.bar != bar || anew;
        let was_at = [self.bar[0], self.bar[1]];
        self.skin = Some(skin);
        self.scale = scale;
        self.bar_was = std::mem::replace(&mut self.bar, bar);
        let before = std::mem::replace(&mut self.layout, layout);
        // Tiles that stay slide to where they go, once the bar is out.
        let shift = if vertical_of(&self.cfg) {
            (was_at[1] - bar[1]) / scale
        } else {
            (was_at[0] - bar[0]) / scale
        };
        let slides = self.out
            && !anew
            && self.world.animations
            && shift.abs() < area[if vertical_of(&self.cfg) { 3 } else { 2 }] / scale;
        self.slides = slides.then_some(shift);
        self.scroll_wanted = self.scroll_wanted.min(self.layout.beyond());
        self.scroll = self.scroll.min(self.layout.beyond());
        for picture in tiles.iter().flat_map(pictures_of) {
            self.pictures.want(&picture);
        }
        self.ask_weather();
        self.ask_agenda();
        self.follow_readings();
        if let Err(error) = self.lay(tiles, anew, before.places != self.layout.places) {
            log::warn!("bar: {error}");
        }
        if moved {
            if let Err(error) = self.lay_ground() {
                log::warn!("bar: {error}");
            }
            self.glides = lifted != lift && self.out;
            self.settle_window();
            self.glides = false;
        }
        self.place_row();
        self.describe();
        self.sync_monitor();
    }

    /// Readings are taken only while something shows them.
    pub(super) fn follow_readings(&self) {
        use crate::on_screen::Shown as Reading;
        let on = |widget: &str| {
            self.out && !self.dark && {
                let any = |pin: &config::PinnedApp| {
                    pin.kind == "widget" && cards::widget_of(pin) == widget
                };
                // A group shows its widgets too while it is open.
                let group = self.desk.flyout.as_ref().map(|flyout| flyout.id.as_str());
                self.cfg
                    .pinned
                    .iter()
                    .any(|pin| any(pin) || (group == Some(&pin.id) && pin.children.iter().any(any)))
            }
        };
        let kinds = [
            ("system", Reading::Stats),
            ("wifi", Reading::Wifi),
            ("bluetooth", Reading::Bluetooth),
            ("devices", Reading::Devices),
            ("mail", Reading::Mail),
        ];
        let kinds = kinds.into_iter().filter(|(widget, _)| on(widget));
        crate::on_screen::follow(kinds.map(|(_, reading)| reading).collect());
    }

    /// Every ten minutes while the dock is out, and only for places on it.
    fn ask_weather(&mut self) {
        if !self.out {
            return;
        }
        let now = Instant::now();
        for pin in &self.cfg.pinned {
            let Some((place, latitude, longitude)) = cards::weather_place(pin) else {
                continue;
            };
            if self.asked.get(&place).is_some_and(|again| now < *again) {
                continue;
            }
            self.asked
                .insert(place.clone(), now + Duration::from_secs(600));
            std::thread::spawn(move || {
                let answer = crate::weather::current(latitude, longitude)
                    .ok()
                    .and_then(|now| serde_json::from_value(now).ok());
                tell(Tell::Weather(place, answer.ok_or(())));
            });
        }
    }

    /// Every half an hour while the dock is out, if there is any and the day
    /// is used.
    fn ask_agenda(&mut self) {
        let now = Instant::now();
        let early = self.asked.get(AGENDA).is_some_and(|again| now < *again);
        if !self.out || early || !self.cfg.uses("day") {
            return;
        }
        let wait = Duration::from_secs(1800);
        self.asked.insert(AGENDA.into(), now + wait);
        std::thread::spawn(|| {
            if super::agenda::any() {
                let (events, well) = super::agenda::look();
                tell(Tell::Agenda(events, well));
            }
        });
    }

    /// Put the tiles on the bar, keeping those that are there.
    fn lay(&mut self, tiles: Vec<Tile>, anew: bool, moved: bool) -> Result<()> {
        let mut old: Vec<Option<Shown>> = std::mem::take(&mut self.shown)
            .into_iter()
            .map(Some)
            .collect();
        let children = self.row.Children()?;
        let mut touched = Vec::new();
        let mut born = Vec::new();
        for (at, tile) in tiles.into_iter().enumerate() {
            let place = self.layout.places[at];
            let kept = old
                .iter_mut()
                .find(|shown| {
                    shown.as_ref().is_some_and(|shown| {
                        shown.tile.id == tile.id
                            && std::mem::discriminant(&shown.tile.face)
                                == std::mem::discriminant(&tile.face)
                            && shown.place.length == place.length
                            && !anew
                    })
                })
                .and_then(Option::take);
            let shown = match kept {
                Some(mut shown) => {
                    if shown.tile != tile {
                        shown.tile = tile;
                        touched.push(at);
                    }
                    if let Some(moved) = self.slides {
                        shown.shift += shown.place.at + moved - place.at;
                    }
                    shown.place = place;
                    shown
                }
                None => {
                    touched.push(at);
                    // One that only got another size was there already.
                    let was = |shown: &Shown| shown.tile.id == tile.id;
                    if !old.iter().flatten().any(was) {
                        born.push(tile.id.clone());
                    }
                    self.make(tile, place)?
                }
            };
            self.shown.push(shown);
        }
        // One that is there again with another size is not seen to go.
        let still = |id: &str| self.shown.iter().any(|shown| shown.tile.id == id);
        let (again, old): (Vec<Shown>, Vec<Shown>) = old
            .into_iter()
            .flatten()
            .partition(|one| still(&one.tile.id));
        let resized = !again.is_empty();
        for one in again {
            let _ = children.Remove(&one.visual);
        }
        let flung = self.flung.take();
        let (flung, old): (Vec<Shown>, Vec<Shown>) = old
            .into_iter()
            .partition(|one| flung.as_deref() == Some(&one.tile.id));
        let left = !flung.is_empty();
        for one in flung {
            let _ = children.Remove(&one.visual);
        }
        let old: Vec<SpriteVisual> = old.into_iter().map(|one| one.visual).collect();
        let others = left || !born.is_empty() || !old.is_empty();
        let changes = anew || moved || resized || others;
        if self.enchanted(changes) {
            self.begin_spell(&born, old, false);
        } else if self.slides.is_some()
            && others
            && self.flows_until.is_none()
            && self.world.animations
        {
            self.begin_spell(&born, old, true);
        } else {
            if changes {
                // Somebody else moves things now.
                self.end_spell();
            }
            for gone in old {
                let _ = children.Remove(&gone);
            }
        }
        if anew || moved {
            self.new_wave();
        }
        self.over = self.over.filter(|&at| at < self.shown.len());
        self.target = self.target.filter(|&at| at < self.shown.len());
        self.focus = self.focus.filter(|&at| at < self.shown.len());
        for at in touched {
            self.paint_tile(at);
        }
        self.pose();
        self.wake();
        Ok(())
    }

    pub(super) fn new_wave(&mut self) {
        let items = self.shown.iter().map(|shown| Item {
            center: shown.place.at + shown.place.length / 2.0,
            length: shown.place.length,
            grows: shown.tile.grows(),
        });
        self.wave = Wave::new(items.collect());
    }

    fn make(&self, tile: Tile, place: layout::Place) -> Result<Shown> {
        let compositor = &self.paint.compositor;
        let visual = compositor.CreateSpriteVisual()?;
        let size = self.canvas(place.length);
        visual.SetSize(Vector2::new(size[0], size[1]))?;
        let zoom = self.cfg.zoom.max(1.0);
        let grows = tile.grows() && self.cfg.magnification && zoom > 1.01;
        let sharp: &[f32] = if grows { &[1.0, zoom] } else { &[1.0] };
        let mut faces = Vec::new();
        for zoom in sharp {
            let surface = self.paint.surface(size.map(|side| side * zoom))?;
            let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
            faces.push((*zoom, surface, brush));
        }
        visual.SetBrush(&faces[0].2)?;
        self.row.Children()?.InsertAtTop(&visual)?;
        Ok(Shown {
            tile,
            place,
            visual,
            faces,
            face: 0,
            shift: 0.0,
            part: 1.0,
            slides: 0.0,
            window: None,
            bars: RefCell::default(),
        })
    }

    /// The picture of a tile with its room around, in pixels.
    fn canvas(&self, length: f32) -> [f32; 2] {
        let size = self.layout.size;
        let (w, h) = if self.vertical() {
            (size, length)
        } else {
            (length, size)
        };
        [w, h].map(|side| ((side + ROOM * 2.0) * self.scale).ceil())
    }

    /// The graphics card was changed for another: everything is drawn again.
    fn renew(&mut self) {
        log::info!("bar: drawing with the graphics card there is now");
        if self.paint.renew().is_ok() {
            for at in 0..self.shown.len() {
                self.paint_tile(at);
            }
            let _ = self.lay_ground();
            // The notch and whatever is open too.
            self.hint.hide();
            self.notch.touch();
            self.desk.touch();
            if let Some(open) = &mut self.desk.prefs {
                open.panel.touch();
            }
            self.wake();
        }
        self.lost.set(false);
    }

    pub(super) fn paint_all(&self) {
        for at in 0..self.shown.len() {
            self.paint_tile(at);
        }
    }

    pub(super) fn paint_tile(&self, at: usize) {
        let (Some(shown), Some(skin)) = (self.shown.get(at), &self.skin) else {
            return;
        };
        let find = |picture: &Picture| self.pictures.get(picture);
        let look = Look {
            skin,
            size: self.layout.size,
            gap: self.cfg.spacing as f32,
            edge: &self.cfg.edge,
            over: [self.over, self.target].contains(&Some(at)) && self.dragged().is_none()
                || self.target == Some(at),
            pressed: self.target == Some(at) || self.pressed(at),
            focus: self.focus == Some(at),
            dots: self.cfg.show_indicators,
            launching: acts::starting(self, shown),
            end: self.end.as_ref() == Some(&shown.tile.id),
            goes: self.gallery_open(),
            still: !self.world.animations,
            find: &find,
        };
        let width = if self.vertical() {
            self.layout.size
        } else {
            shown.place.length
        };
        for (zoom, surface, _) in &shown.faces {
            let drawn = self.paint.draw(surface, self.scale * zoom, |pen| {
                draw::tile(pen, &shown.tile, width, &look)
            });
            if let Err(error) = drawn {
                if gone(&error) {
                    self.lost.set(true);
                    return;
                }
                log::warn!("bar: tile was not drawn: {error}");
            }
        }
        if let Err(error) = self.dance(shown, width, &look) {
            log::debug!("bar: {error}");
        }
    }

    /// The bars of what plays: made once, and from there on it is Windows that
    /// moves them. Nothing is painted because they dance.
    fn dance(&self, shown: &Shown, width: f32, look: &Look) -> Result<()> {
        use super::songs;
        let size = look.size;
        let card = match &shown.tile.face {
            Face::Card(card) if !look.over && !look.still && !self.vertical() => Some(card),
            _ => None,
        };
        let card = card.filter(|card| songs::dances(card, width, size));
        let mut kept = shown.bars.borrow_mut();
        let Some(card) = card else {
            if let Some(bars) = kept.take() {
                shown.visual.Children()?.Remove(&bars.all)?;
            }
            return Ok(());
        };
        let ink = songs::bars_ink(card, look);
        let scale = self.scale;
        let is = [width, size, scale].map(f32::to_bits);
        let is = [
            is[0],
            is[1],
            is[2],
            u32::from(ink[0]) << 8 | u32::from(ink[1]),
            ink[2].into(),
        ];
        if kept.as_ref().is_some_and(|bars| bars.is == is) {
            win::hear_beat(|| super::hear(News::Beat));
            return Ok(());
        }
        if let Some(bars) = kept.take() {
            shown.visual.Children()?.Remove(&bars.all)?;
        }
        let mut each = Vec::new();
        let compositor = &self.paint.compositor;
        let all = compositor.CreateContainerVisual()?;
        let [left, middle] = songs::dances_at([ROOM, ROOM, width, size], size);
        let [wide, tall] = songs::BAR.map(|side| (side * size * scale).round().max(2.0));
        let colour = windows::UI::Color {
            A: 255,
            R: ink[0],
            G: ink[1],
            B: ink[2],
        };
        let brush = compositor.CreateColorBrushWithColor(colour)?;
        // None goes with another: they are different long.
        let steps = [
            (0.92, [0.35, 0.8, 0.45, 0.95]),
            (1.14, [0.7, 0.3, 1.0, 0.5]),
            (0.84, [1.0, 0.45, 0.75, 0.3]),
            (1.26, [0.5, 0.95, 0.35, 0.8]),
            (1.02, [0.8, 0.4, 0.9, 0.55]),
        ];
        for (nth, (long, ways)) in steps.into_iter().enumerate() {
            let bar = compositor.CreateSpriteVisual()?;
            bar.SetBrush(&brush)?;
            bar.SetSize(Vector2::new(wide, tall))?;
            let x = ((left + nth as f32 * songs::step(size)) * scale).round();
            bar.SetOffset(Vector3::new(x, (middle * scale - tall / 2.0).round(), 0.0))?;
            bar.SetCenterPoint(Vector3::new(0.0, tall / 2.0, 0.0))?;
            let moves = compositor.CreateVector3KeyFrameAnimation()?;
            for (at, way) in ways.iter().chain(&ways[..1]).enumerate() {
                let part = at as f32 / ways.len() as f32;
                moves.InsertKeyFrame(part, Vector3::new(1.0, *way, 1.0))?;
            }
            moves.SetDuration(Duration::from_secs_f32(long).into())?;
            moves.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            bar.StartAnimation(windows::core::h!("Scale"), &moves)?;
            all.Children()?.InsertAtTop(&bar)?;
            each.push(bar);
        }
        shown.visual.Children()?.InsertAtTop(&all)?;
        *kept = Some(Bars { all, each, is });
        drop(kept);
        // Until it is heard they dance by themselves.
        win::hear_beat(|| super::hear(News::Beat));
        Ok(())
    }

    /// The bars as high as it sounds. True while there are some to be seen.
    fn beats(&self) -> bool {
        let Some(level) = win::beat() else {
            return false;
        };
        let compositor = &self.paint.compositor;
        let seconds = (crate::clock::now_ms() % 100_000) as f32 / 1000.0;
        let ways = crate::beats::bars::<{ super::songs::BARS }>(level, seconds);
        let mut some = false;
        for shown in &self.shown {
            let kept = shown.bars.borrow();
            let Some(bars) = kept.as_ref() else { continue };
            some = true;
            for (bar, way) in bars.each.iter().zip(ways) {
                let goes = || -> Result<()> {
                    let moves = compositor.CreateVector3KeyFrameAnimation()?;
                    moves.InsertKeyFrame(1.0, Vector3::new(1.0, way, 1.0))?;
                    // A little longer than there is to the next: it never stops.
                    moves.SetDuration(Duration::from_millis(110).into())?;
                    bar.StartAnimation(windows::core::h!("Scale"), &moves)
                };
                if let Err(error) = goes() {
                    log::debug!("bar: {error}");
                }
            }
        }
        some
    }

    /// The fill and the outline of the bar, its shadow and the blur behind it.
    fn lay_ground(&mut self) -> Result<()> {
        let Some(skin) = &self.skin else {
            return Ok(());
        };
        let compositor = &self.paint.compositor;
        let [w, h] = [self.bar[2], self.bar[3]];
        let radius = (skin.radius * self.scale).min(w.min(h) / 2.0);
        let back = skin.back;
        #[cfg(debug_assertions)]
        if let Ok(mut stands) = super::paint::STANDS.lock() {
            if *stands != self.bar {
                *stands = self.bar;
                self.ground.back = Back::Nothing;
            }
        }
        if back != Back::Nothing && self.ground.blur.is_none() {
            let blur = compositor.CreateSpriteVisual()?;
            let shape = compositor.CreateRoundedRectangleGeometry()?;
            blur.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
            self.root.Children()?.InsertAtBottom(&blur)?;
            self.ground.blur = Some((blur, shape));
        }
        if let Some((blur, shape)) = &self.ground.blur {
            if back != Back::Nothing && self.ground.back != back {
                blur.SetBrush(&self.paint.behind(back, skin.dark)?)?;
                self.ground.back = back;
            }
            blur.SetIsVisible(back != Back::Nothing)?;
            // Half a pixel in: the outline covers its edge.
            let edge = 0.5;
            blur.SetSize(Vector2::new(w, h))?;
            shape.SetOffset(Vector2::new(edge, edge))?;
            shape.SetSize(Vector2::new(w - edge * 2.0, h - edge * 2.0))?;
            shape.SetCornerRadius(Vector2::new(radius, radius))?;
        }
        let around = AROUND * self.scale;
        let size = [w + around * 2.0, h + around * 2.0];
        if self.ground.surface.as_ref().map(|(_, had)| *had) != Some(size) {
            let surface = self.paint.surface(size)?;
            let brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
            self.ground.fill.SetBrush(&brush)?;
            self.ground.fill.SetSize(Vector2::new(size[0], size[1]))?;
            self.ground.surface = Some((surface, size));
        }
        let Some((surface, _)) = &self.ground.surface else {
            return Ok(());
        };
        let pad = (self.cfg.edge_gap as f32).clamp(4.0, 18.0);
        let box4 = [AROUND, AROUND, w / self.scale, h / self.scale];
        self.paint.draw(surface, self.scale, |pen| {
            if skin.fill.1 > 0.0 {
                // A thick pane is further from what is under it.
                let (falls, much) = match skin.finish {
                    Finish::Polished => ([pad * 0.36, pad * 0.72], 0.18),
                    _ => ([pad / 3.0, pad * 2.0 / 3.0], 0.16),
                };
                pen.shadow(box4, radius / self.scale, falls, ([0; 3], much))?;
                if matches!(skin.finish, Finish::Dew(_)) {
                    // It almost touches what is under it.
                    let near = [1.0, 2.5];
                    pen.shadow(box4, radius / self.scale, near, ([0; 3], 0.2))?;
                }
            }
            pen.material(box4, radius / self.scale, skin.fill, skin)
        })
    }

    /// The windows on the screen.
    /// The ground of the bar as it was before, on its way to how it is: `left`
    /// pixels from its place along the bar, and `part` as long.
    pub(super) fn stretch_ground(&self, left: f32, part: f32) {
        let around = (REACH * self.scale).ceil();
        let vertical = self.vertical();
        let put = |visual: &SpriteVisual, at: f32| {
            let of = |along: f32, across: f32| {
                if vertical {
                    [across, along]
                } else {
                    [along, across]
                }
            };
            // From the end of the bar itself, which has its shadow around.
            let [x, y] = of(around - at, 0.0);
            let _ = visual.SetCenterPoint(Vector3::new(x, y, 0.0));
            let [x, y] = of(part, 1.0);
            let _ = visual.SetScale(Vector3::new(x, y, 1.0));
            let [x, y] = of(at + left, at);
            let _ = visual.SetOffset(Vector3::new(x, y, 0.0));
        };
        put(&self.ground.fill, around - AROUND * self.scale);
        if let Some((blur, _)) = &self.ground.blur {
            put(blur, around);
        }
    }

    pub(super) fn settle_window(&mut self) {
        let around = (REACH * self.scale).ceil();
        let [x, y, w, h] = self.bar;
        // Windows moves a window one picture of the screen before what is in
        // it: this one is as long as the screen, and only what is in it moves.
        let [left, top, wide, tall] = self.stage();
        self.corner = [left, top];
        let offset = |visual: &SpriteVisual, at: f32| {
            let _ = visual.SetOffset(Vector3::new(at, at, 0.0));
        };
        offset(&self.ground.fill, around - AROUND * self.scale);
        if let Some((blur, _)) = &self.ground.blur {
            offset(blur, around);
        }
        // Hidden, it is left with nothing on it: Windows shows a window one
        // frame before what is new on it, and the whole bar was seen there.
        let _ = self.root.SetIsVisible(self.out && w > 0.0);
        if !self.out || w <= 0.0 {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            self.hands.hide();
            return;
        }
        let above = if self.cfg.always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        unsafe {
            let _ = SetWindowPos(
                self.window,
                Some(above),
                self.corner[0] as i32,
                self.corner[1] as i32,
                wide as i32,
                tall as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.stand_there();
        self.reach();
        // What smart hiding looks at: the bar's strip of the screen.
        let [left, top, wide, tall] = self.area;
        let strip = if self.vertical() {
            [x, top, w, tall]
        } else {
            [left, y, wide, h]
        }
        .map(|side| side as i32);
        *crate::DOCK_HOME_RECT
            .lock()
            .unwrap_or_else(|e| e.into_inner()) =
            (strip[0], strip[1], strip[0] + strip[2], strip[1] + strip[3]);
    }

    /// From the bar to the edge of the screen it stands on: a hand that goes
    /// there without looking is on the tile over it, and need not aim.
    fn rest(&self) -> f32 {
        let [x, y, w, h] = self.bar;
        let [left, top, wide, tall] = self.area;
        let rest = match self.cfg.edge.as_str() {
            "top" => y - top,
            "left" => x - left,
            "right" => left + wide - (x + w),
            _ => top + tall - (y + h),
        };
        let near = (0.0..=48.0 * self.scale).contains(&rest);
        if near {
            rest
        } else {
            0.0
        }
    }

    /// What can be touched: the bar, and over it the icons that grow while the
    /// pointer is on them.
    pub(super) fn reach(&self) {
        // Hidden, it would lose the button that is down.
        if self.press.as_ref().is_some_and(|press| press.edge) {
            return;
        }
        if !self.out || self.leaves_at.is_some() {
            self.hands.hide();
            return;
        }
        let [x, y, w, h] = self.bar;
        let grown = if self.near && self.layout.beyond() <= 0.0 {
            (((self.cfg.zoom.max(1.0) - 1.0) * self.layout.size + 6.0) * self.scale).ceil()
        } else {
            0.0
        };
        let rest = self.rest();
        let more = grown + rest;
        let place = match self.cfg.edge.as_str() {
            "top" => [x, y - rest, w, h + more],
            "left" => [x - rest, y, w + more, h],
            "right" => [x - grown, y, w + more, h],
            _ => [x, y - grown, w, h + more],
        };
        self.hands.place(place, self.cfg.always_on_top);
        self.desk.raise();
        self.hint.raise();
    }

    /// Where the tiles begin, once scrolled.
    fn place_row(&self) {
        let around = (REACH * self.scale).ceil();
        let back = -(self.scroll * self.scale).round();
        let at = if self.vertical() {
            [around, around + back]
        } else {
            [around + back, around]
        };
        let _ = self.row.SetOffset(Vector3::new(at[0], at[1], 0.0));
        let clipped = || -> Result<()> {
            if self.layout.beyond() <= 0.0 {
                return self.row.SetClip(None);
            }
            // What does not fit is cut at the bar's ends, not over it.
            let clip = self.paint.compositor.CreateInsetClip()?;
            let [w, h] = [self.bar[2], self.bar[3]];
            // Before the round corners.
            let ends = (6.0 * self.scale).round();
            let far = -10_000.0;
            if self.vertical() {
                self.row.SetSize(Vector2::new(w, h - back - ends))?;
                clip.SetTopInset(ends - back)?;
                clip.SetLeftInset(far)?;
                clip.SetRightInset(far)?;
            } else {
                self.row.SetSize(Vector2::new(w - back - ends, h))?;
                clip.SetLeftInset(ends - back)?;
                clip.SetTopInset(far)?;
                clip.SetBottomInset(far)?;
            }
            self.row.SetClip(&clip)
        };
        if let Err(error) = clipped() {
            log::debug!("bar: {error}");
        }
    }

    pub(super) fn wake(&mut self) {
        if !self.moves {
            self.moves = true;
            self.last = Instant::now();
        }
    }

    /// The pointer on the bar, from its corner and in units.
    fn pointer(&mut self) -> Option<[f32; 2]> {
        if !self.near {
            return None;
        }
        let [px, py] = self.on_bar()?;
        let [w, h] = [self.bar[2], self.bar[3]].map(|side| side / self.scale);
        // Over an icon that grew it is still on the bar.
        let reach = if self.over.is_some() {
            (self.cfg.zoom.max(1.0) - 1.0) * self.layout.size + 6.0
        } else {
            0.0
        };
        // And down to the edge of the screen, where the hands go too.
        let rest = self.rest() / self.scale;
        let mut room = [-reach, -reach, w + reach, h + reach];
        match self.cfg.edge.as_str() {
            "top" => room[1] = room[1].min(-rest),
            "left" => room[0] = room[0].min(-rest),
            "right" => room[2] = room[2].max(w + rest),
            _ => room[3] = room[3].max(h + rest),
        }
        if px >= room[0] && py >= room[1] && px < room[2] && py < room[3] {
            return Some([px, py]);
        }
        if self.press.is_none() {
            self.pointer_left();
        }
        None
    }

    fn find_over(&mut self, along: Option<f32>) {
        let over = along.and_then(|along| self.layout.at(along));
        if over != self.over {
            let was = std::mem::replace(&mut self.over, over);
            for at in [was, over].into_iter().flatten() {
                self.paint_tile(at);
            }
            self.over_changed();
        }
    }

    /// What is under the hand, before its click is seen to. On a busy PC the
    /// way there and the click come together, with no frame between them: it
    /// would go to what the hand was on before.
    pub(super) fn see_hand(&mut self) {
        if !self.out || self.dropping || self.press.is_some() || self.leaves_at.is_some() {
            return;
        }
        if !std::mem::replace(&mut self.near, true) {
            self.comings.pointer(true, Instant::now());
            self.reach();
        }
        let along = self.pointer();
        let along = along.map(|[x, y]| if self.vertical() { y } else { x });
        self.find_over(along.map(|along| along + self.scroll));
    }

    fn frame(&mut self) {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if let Some(press) = &self.press {
            // One that was let go is not taken anywhere by where the hand is.
            if press.left.is_none() || super::hands::pressed() {
                self.hold();
            }
            self.press_ends();
        }
        if self.dropping {
            self.show_drop();
        }
        let dragging = self.dragged().is_some();
        let still = !self.out || self.dropping;
        let pointer = self.pointer().filter(|_| !still);
        let along = pointer.map(|[x, y]| if self.vertical() { y } else { x });
        self.scroll_at_ends(along, dt);
        let along = along.map(|along| along + self.scroll);
        self.find_over(along.filter(|_| !dragging));
        let grows = self.cfg.magnification && self.layout.beyond() <= 0.0 && !dragging;
        let how = Manner {
            size: self.layout.size,
            zoom: self.cfg.zoom,
            springy: self.cfg.magnify_style == "spring",
            calm: !self.world.animations,
        };
        let notch = self.step_notch(dt) & self.step_desk(dt) & self.step_card();
        self.end_show();
        if !self.out {
            self.moves = !notch;
            return;
        }
        self.wave.pressed = (0..self.shown.len()).find(|&at| self.pressed(at) && !dragging);
        let mut rests = self.wave.step(along.filter(|_| grows), how, dt);
        rests &= notch & self.step_spell();
        // While it lasts, the spell has them.
        if self
            .spell
            .as_ref()
            .is_none_or(super::magic::Spell::only_light)
        {
            rests &= self.settle_tiles(dt);
        }
        let close = 1.0 - (-dt / 0.07).exp();
        if (self.scroll_wanted - self.scroll).abs() > 0.3 && self.world.animations {
            self.scroll += (self.scroll_wanted - self.scroll) * close;
            self.place_row();
            rests = false;
        } else if self.scroll != self.scroll_wanted {
            self.scroll = self.scroll_wanted;
            self.place_row();
        }
        self.pose();
        if self.stale && !dragging {
            self.refresh();
        }
        // While the pointer is here every frame looks where it is.
        self.moves = !rests || pointer.is_some() || self.press.is_some() || self.dropping;
    }

    /// Bring every tile closer to its place, or to the side of a gap.
    fn settle_tiles(&mut self, dt: f32) -> bool {
        let gap = self.drop_gap.filter(|_| self.dropping);
        let aside = self.layout.size * 0.32;
        let calm = !self.world.animations;
        let close = if calm { 1.0 } else { 1.0 - (-dt / 0.055).exp() };
        let held = self.dragged().map(|(at, _)| at);
        let mut rests = true;
        for (at, shown) in self.shown.iter_mut().enumerate() {
            if held == Some(at) {
                continue;
            }
            let wanted = match gap {
                Some(gap) if at >= gap => aside,
                Some(_) => -aside,
                None => 0.0,
            };
            let left = wanted - shown.shift;
            if left.abs() < 0.2 {
                shown.shift = wanted;
            } else {
                shown.shift += left * close;
                rests = false;
            }
        }
        rests
    }

    /// Near an end of a bar that does not fit, it moves by itself.
    fn scroll_at_ends(&mut self, along: Option<f32>, dt: f32) {
        let (Some(along), true) = (along, self.layout.beyond() > 0.0) else {
            return;
        };
        let near = 34.0;
        let pull = if along < near {
            along / near - 1.0
        } else {
            1.0 - ((self.layout.shown - along) / near).min(1.0)
        };
        if pull != 0.0 {
            self.scroll_to(self.scroll_wanted + pull.clamp(-1.0, 1.0) * 420.0 * dt);
        }
    }

    /// Everything where the wave has it.
    fn pose(&mut self) {
        let vertical = self.vertical();
        let (size, pad) = (self.layout.size, self.layout.pad);
        let away = if matches!(self.cfg.edge.as_str(), "left" | "top") {
            1.0
        } else {
            -1.0
        };
        let scale = self.scale;
        // The corner of a widget (`draw::corner_of`).
        let round = self.skin.as_ref().map_or(20.0, |skin| skin.radius);
        let round = super::corners::on_dock(round, size, size);
        let held = self.dragged().map(|(at, drag)| {
            let [x, y] = drag.at;
            let (along, across) = if vertical { (y, x) } else { (x, y) };
            let from = [
                along + self.scroll - drag.grab[0] - ROOM,
                across - drag.grab[1] - ROOM,
            ];
            (at, from)
        });
        for (at, (shown, pose)) in self.shown.iter_mut().zip(self.wave.poses()).enumerate() {
            let Pose {
                scale: grown,
                lift,
                push,
            } = pose;
            let cast = self
                .spell
                .as_ref()
                .and_then(|spell| spell.of(&shown.tile.id));
            let (grown, lift) = match &cast {
                Some(cast) => (grown * cast.scale, lift + cast.lift * size),
                None => (grown, lift),
            };
            if let Some(cast) = &cast {
                let _ = shown.visual.SetOpacity(cast.alpha);
                let _ = shown.visual.SetRotationAngleInDegrees(cast.turn);
            }
            let rests = grown == 1.0 && lift == 0.0 && push == 0.0 && shown.shift == 0.0;
            let taken = held.is_some_and(|(held, _)| held == at);
            let begins = shown.place.at + push + shown.shift;
            let (part, first) = match taken {
                true => (1.0, false),
                false => self.layout.at_end(begins, shown.place.length, self.scroll),
            };
            // A long one keeps its beginning, which says what it is, with round
            // corners, down to the place of an icon; from there on it shrinks
            // as an icon does.
            let long = shown.place.length;
            // A little less than an icon: what it says begins right after.
            let least = if long > size * 1.5 { size * 0.92 } else { long };
            let stays = (part * long).max(least);
            let shrinks = (part * long / least.max(1.0)).min(1.0);
            let grown = grown * shrinks.max(0.01);
            if cast.is_none() && shown.part != part {
                // The last of it is not seen at all: it would be a speck.
                let seen = ((shrinks - 0.3) / 0.5).clamp(0.0, 1.0);
                let _ = shown.visual.SetOpacity(seen);
                shown.part = part;
                let cut = (stays < long - 0.5).then_some(stays);
                if let Err(error) = shown.cut(&self.paint, cut, [size, round], scale) {
                    log::debug!("bar: {error}");
                }
            }
            let slides = if first { long - stays } else { 0.0 };
            shown.slides = slides;
            let mut along = shown.place.at - ROOM + push + shown.shift + slides;
            let mut across = pad[1] - ROOM + away * lift;
            if let Some((_, from)) = held.filter(|(held, _)| *held == at) {
                [along, across] = from;
            }
            let at = if vertical {
                [across, along]
            } else {
                [along, across]
            };
            let at = at.map(|units| units * scale);
            // At rest on whole pixels, so nothing is blurred.
            let at = if rests { at.map(f32::round) } else { at };
            let _ = shown.visual.SetOffset(Vector3::new(at[0], at[1], 0.0));
            // It grows from the edge the bar is on.
            let length = shown.place.length;
            let middle = ROOM
                + if vertical {
                    length
                } else {
                    size.min(length).max(length)
                } / 2.0;
            let from = match self.cfg.edge.as_str() {
                "top" => [middle, ROOM],
                "left" => [ROOM, middle],
                "right" => [ROOM + size, middle],
                _ => [middle, ROOM + size],
            };
            let from = match (part < 1.0, vertical) {
                (false, _) => from,
                // Against the end of the bar, and in the middle across it.
                (true, true) => [ROOM + size / 2.0, ROOM + if first { stays } else { 0.0 }],
                (true, false) => [ROOM + if first { stays } else { 0.0 }, ROOM + size / 2.0],
            };
            let from = from.map(|units| units * scale);
            let _ = shown
                .visual
                .SetCenterPoint(Vector3::new(from[0], from[1], 0.0));
            let _ = shown.visual.SetScale(Vector3::new(grown, grown, 1.0));
            let face = usize::from(cast.is_none() && grown > 1.01).min(shown.faces.len() - 1);
            if face != shown.face {
                shown.face = face;
                let _ = shown.visual.SetBrush(&shown.faces[face].2);
            }
        }
    }

    /// Out of the notch, or into it, as one body. How long it takes; None when
    /// there is no notch for it, or nothing is to move.
    pub(super) fn flow(&mut self, out: bool) -> Option<Duration> {
        let [x, y, w, h] = self.bar;
        if !self.world.animations || w <= 0.0 {
            return None;
        }
        let line = self.skin.as_ref()?.line;
        let edge = self.cfg.edge.as_str();
        let from = self.card_into.filter(|_| out);
        let pill = || self.notch.body(edge, &self.paint);
        let [px, py, pw, ph] = from.or_else(pill)?;
        let vertical = self.vertical();
        let (long, deep) = if vertical { (h, w) } else { (w, h) };
        let begins = if vertical { py - y } else { px - x };
        let (runs, thick) = if vertical { (ph, pw) } else { (pw, ph) };
        let away = match edge {
            "top" => py - y,
            "left" => px - x,
            "right" => x + w - (px + pw),
            _ => y + h - (py + ph),
        };
        // What is far from it, or longer than it, is another thing.
        let room = REACH * self.scale * 0.8;
        if away.abs() + thick > room + deep || begins < -room || begins + runs > long + room {
            return None;
        }
        let radius = self.skin.as_ref()?.radius * self.scale;
        let body = super::body::Body {
            long,
            deep,
            round: radius.min(w.min(h) / 2.0),
            pill: [begins, begins + runs, away, away + thick],
        };
        let around = (REACH * self.scale).ceil();
        let made = || -> Result<Duration> {
            // Where a slide may have left it.
            self.root.StopAnimation(windows::core::h!("Offset"))?;
            self.root.SetOffset(self.base())?;
            self.root.StopAnimation(windows::core::h!("Opacity"))?;
            self.root.SetOpacity(1.0)?;
            let on = super::liquid::On {
                compositor: &self.paint.compositor,
                factory: &super::paint::Paint::shapes()?,
                root: &self.root,
                row: &self.row,
                line,
                scale: self.scale,
                bar: [around, around, w, h],
                edge,
            };
            self.liquid.flow(&on, body, out)
        };
        match made() {
            Ok(time) => {
                self.flows_until = Some(Instant::now() + time);
                Some(time)
            }
            Err(error) => {
                log::warn!("bar: it did not flow: {error}");
                self.settle_body();
                None
            }
        }
    }

    /// Nothing of the way between them is left.
    pub(super) fn settle_body(&mut self) {
        self.flows_until = None;
        self.liquid.done(&self.root, &self.row);
    }

    /// The window of the bar: all along its edge of the screen.
    fn stage(&self) -> [f32; 4] {
        let around = (REACH * self.scale).ceil();
        let [ax, ay, aw, ah] = self.area;
        let [x, y, w, h] = self.bar;
        let (dx, dy) = crate::make_room::inward(&self.cfg.edge, self.lift);
        match self.vertical() {
            true => [x - dx as f32 - around, ay, w + around * 2.0, ah],
            false => [ax, y - dy as f32 - around, aw, h + around * 2.0],
        }
    }
    /// Where the bar and what is around it begin in that window.
    fn base(&self) -> Vector3 {
        let around = (REACH * self.scale).ceil();
        let [left, top, ..] = self.stage();
        Vector3::new(self.bar[0] - around - left, self.bar[1] - around - top, 0.0)
    }
    /// It is there, unless something is taking it there.
    fn stand_there(&self) {
        let base = self.base();
        let same = self.based.get() == [base.X, base.Y];
        let slides = self.slides_until.get();
        let slides = slides.is_some_and(|end| Instant::now() < end);
        if self.glides || (slides && !same) {
            return self.glide();
        }
        if !slides {
            let _ = self.root.StopAnimation(windows::core::h!("Offset"));
            let _ = self.root.SetOffset(base);
            self.based.set([base.X, base.Y]);
        }
    }
    /// Somebody began to dictate, or is done: it goes there and is not seen to
    /// jump.
    fn glide(&self) {
        let moved = || -> Result<()> {
            let what = windows::core::h!("Offset");
            if !self.world.animations {
                self.root.StopAnimation(what)?;
                return self.root.SetOffset(self.base());
            }
            let way = self.paint.compositor.CreateVector3KeyFrameAnimation()?;
            way.InsertExpressionKeyFrame(0.0, windows::core::h!("this.StartingValue"))?;
            way.InsertKeyFrameWithEasingFunction(1.0, self.base(), &self.ease[0])?;
            let long = super::motion::STEPS_ASIDE;
            way.SetDuration(long.into())?;
            self.slides_until.set(Some(Instant::now() + long));
            self.based.set([self.base().X, self.base().Y]);
            self.root.StartAnimation(what, &way)
        };
        if let Err(error) = moved() {
            log::debug!("bar: {error}");
        }
    }

    /// Whether something of Windows is between the dock and the end of the
    /// screen, as the taskbar: then it does not come from under it.
    fn over_the_taskbar(&self) -> bool {
        let Some(screen) = crate::dock_window::pick_monitor() else {
            return false;
        };
        let ([left, top], [wide, tall]) = (screen.at, screen.size);
        let whole = [left, top, wide as i32, tall as i32].map(|side| side as f32);
        super::comings::beside(&self.cfg.edge, self.area, whole)
    }

    /// Into its edge, or out of it. How long it takes. Over the taskbar it
    /// rises a little, right there where it will be; with nothing under it, it
    /// comes from the end of the screen.
    pub(super) fn slide(&self, out: bool) -> Duration {
        let near = self.over_the_taskbar();
        let long = match out {
            true if self.cfg.springs => Duration::from_millis(330),
            true => super::motion::DOCK_COMES,
            false => super::motion::DOCK_GOES,
        };
        let moved = || -> Result<()> {
            let compositor = &self.paint.compositor;
            let (offset, seen) = (windows::core::h!("Offset"), windows::core::h!("Opacity"));
            // With the animations of Windows off it is there, or it is not.
            if !self.world.animations {
                self.root.StopAnimation(offset)?;
                self.root.StopAnimation(seen)?;
                self.root.SetOpacity(1.0)?;
                return self.root.SetOffset(self.base());
            }
            let depth = match near {
                true => super::motion::RISES.min(self.cfg.edge_gap as f32 + 4.0),
                false => self.layout.depth + self.cfg.edge_gap as f32 + 8.0,
            } * self.scale;
            let hidden = match self.cfg.edge.as_str() {
                "top" => [0.0, -depth],
                "left" => [-depth, 0.0],
                "right" => [depth, 0.0],
                _ => [0.0, depth],
            };
            let rise = self.base();
            let away = Vector3::new(hidden[0], hidden[1], 0.0) + rise;
            let ease = &self.ease[match out {
                true if self.cfg.springs => 2,
                true => 0,
                false => 1,
            }];
            let way = compositor.CreateVector3KeyFrameAnimation()?;
            let much = compositor.CreateScalarKeyFrameAnimation()?;
            // Turned round half way, it goes on from where it is: from the
            // beginning, it would be seen to jump.
            let half = self
                .slides_until
                .get()
                .is_some_and(|end| Instant::now() < end);
            if out && !half {
                self.root.StopAnimation(seen)?;
                self.root.SetOpacity(0.0)?;
                way.InsertKeyFrame(0.0, away)?;
            } else {
                way.InsertExpressionKeyFrame(0.0, windows::core::h!("this.StartingValue"))?;
            }
            much.InsertExpressionKeyFrame(0.0, windows::core::h!("this.StartingValue"))?;
            self.slides_until.set(Some(Instant::now() + long));
            self.based.set([rise.X, rise.Y]);
            let (to, end) = if out { (rise, 1.0) } else { (away, 0.0) };
            way.InsertKeyFrameWithEasingFunction(1.0, to, ease)?;
            // From the end of the screen it is seen all the way.
            let whole = if out && !near { 0.3 } else { 1.0 };
            much.InsertKeyFrame(whole, end)?;
            if whole < 1.0 {
                much.InsertKeyFrame(1.0, end)?;
            }
            way.SetDuration(long.into())?;
            much.SetDuration(long.into())?;
            self.root.StartAnimation(offset, &way)?;
            self.root.StartAnimation(seen, &much)
        };
        if let Err(error) = moved() {
            log::debug!("bar: {error}");
        }
        long
    }

    /// How long until something changes by itself.
    fn until_next(&self) -> Duration {
        let ticks = |shown: &Shown| match &shown.tile.face {
            Face::Card(card) => {
                matches!(card.body, cards::Body::Lines { .. }) || card.part.is_some()
            }
            _ => false,
        };
        let mut wait = Duration::from_secs(60);
        if self.out && !self.dark {
            if self.shown.iter().any(ticks) {
                let ms = 1000 - self.said_at.ms.rem_euclid(1000);
                wait = Duration::from_millis(ms as u64 + 5);
            }
            if self.takes_turns() {
                wait = wait.min(TURN.saturating_sub(self.turned_at.elapsed()));
            }
        }
        match self.next_due() {
            Some(due) => wait.min(due.saturating_duration_since(Instant::now())),
            None => wait,
        }
    }

    /// Whether a card has several things to show.
    fn takes_turns(&self) -> bool {
        let seen = &self.around.readings;
        let several = seen
            .devices
            .as_ref()
            .is_some_and(|all| all.iter().filter(|one| !one.away).count() > 1);
        several
            && self
                .cfg
                .pinned
                .iter()
                .any(|pin| pin.kind == "widget" && cards::widget_of(pin) == "devices")
    }

    /// The clock went on.
    fn tick(&mut self) {
        // A song or a timer on it goes on by itself.
        if self.notch.shows() && !self.step_notch(0.016) {
            self.wake();
        }
        let now = now();
        if now.minute != self.said_at.minute {
            self.look_for_focus();
        }
        if !self.out || self.dark {
            self.said_at = now;
            return;
        }
        // It holds still under the pointer, so it can be read.
        let turns = self.takes_turns() && self.turned_at.elapsed() >= TURN;
        if turns {
            self.turned_at = Instant::now();
            if self.over.is_none() {
                self.around.turn += 1;
            }
        }
        if turns || (now.second, now.minute) != (self.said_at.second, self.said_at.minute) {
            self.refresh();
            self.renew_flyout();
            self.renew_gauge();
        }
    }

    /// All that waits for it. False when it has to end.
    fn turn(&mut self) -> bool {
        let tells = std::mem::take(&mut *TELLS.lock().unwrap_or_else(|e| e.into_inner()));
        if !tells.is_empty() && !self.hear(tells) {
            return false;
        }
        self.hands();
        self.notch_hands();
        self.desk_hands();
        self.prefs_hands();
        self.due();
        self.follow_open();
        // After all that may give her something else to do.
        self.beat_talk();
        if self.lost.get() || self.paint.gone() {
            self.renew();
        }
        true
    }

    fn close(&mut self) {
        self.monitor.close();
        self.shut_prefs();
        WINDOW.store(0, Ordering::Release);
        super::OUT.store(false, Ordering::Release);
        let windows = [
            self.window,
            self.hands.window,
            self.hint.window(),
            self.notch.window(),
            self.notch.hands.window,
        ];
        super::set_notch(0);
        self.desk.all().for_each(super::panel::Panel::destroy);
        for window in windows {
            let _ = unsafe { DestroyWindow(window) };
        }
    }
}

/// Cards with several things to show change this often.
const TURN: Duration = Duration::from_secs(6);

fn vertical_of(cfg: &Config) -> bool {
    matches!(cfg.edge.as_str(), "left" | "right")
}

/// Whether drawing failed because the graphics card is another one now.
fn gone(error: &windows::core::Error) -> bool {
    // DXGI_ERROR_DEVICE_REMOVED, _RESET, _HUNG and D2DERR_RECREATE_TARGET.
    const LOST: [u32; 4] = [0x887a_0005, 0x887a_0007, 0x887a_0006, 0x8899_000c];
    LOST.contains(&(error.code().0 as u32))
}

/// The cover of the song that is on.
pub(super) fn cover_of(media: Option<&Media>) -> Option<Picture> {
    let id = &media?.art_id;
    (!id.is_empty()).then(|| Picture::Data(format!("art:{id}")))
}

/// It shows what is drawn and nothing else: clicks go through it.
pub(super) fn make_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(message),
            hInstance: instance.into(),
            lpszClassName: w!("BookiBar"),
            ..Default::default()
        };
        // A second time, after the bar was turned off and on, it is there.
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT,
            w!("BookiBar"),
            w!(""),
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
        SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)?;
        let set = |what, value: *const c_void| DwmSetWindowAttribute(window, what, value, 4);
        let on = BOOL(1);
        let corners = DWMWCP_DONOTROUND;
        let no_line = 0xffff_fffe_u32;
        crate::win::platform::set_host_blur(
            set(DWMWA_USE_HOSTBACKDROPBRUSH, (&raw const on).cast()).is_ok(),
        );
        let _ = set(DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast());
        let _ = set(DWMWA_BORDER_COLOR, (&raw const no_line).cast());
        Ok(window)
    }
}

/// The bar's window, or 0.
pub(crate) fn window() -> isize {
    WINDOW.load(Ordering::Acquire)
}

/// Keep it over windows that put themselves on top after it.
pub(crate) fn raise() {
    tell(Tell::Raise);
}

/// Whether screen captures see the bar, as they see the dock's other windows.
pub(crate) fn set_capture(visible: bool) {
    let bar = WINDOW.load(Ordering::Acquire);
    if bar != 0 {
        win::set_capture_visible(bar, visible);
        let hint = HINT.load(Ordering::Acquire);
        win::set_capture_visible(hint, visible);
        win::set_capture_visible(PILL.load(Ordering::Acquire), visible);
        tell(Tell::Capture(visible));
    }
}
