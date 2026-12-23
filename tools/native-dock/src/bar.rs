//! The bar: where everything goes, how it grows under the pointer and what a
//! click opens. The measures and colours are those of Booki's page.
use crate::paint::{Align, Color, Icon, Paint};
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::Duration;
use windows::core::{h, w, Interface, Result, BOOL, HSTRING, PCWSTR};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionEasingFunction, ContainerVisual, SpriteVisual,
};
use windows_numerics::{Vector2, Vector3};

const TILE: f32 = 48.0;
const ICON: f32 = 40.0;
const GAP: f32 = 10.0;
const PAD: [f32; 2] = [11.0, 9.0];
const RADIUS: f32 = 20.0;
const ZOOM: f32 = 1.25;
/// Room around the bar for icons that grow, a name above them and the shadow.
const ROOM: [f32; 2] = [40.0, 62.0];
const BELOW: f32 = 12.0;

const INK: Color = 0xfff2f2f2;
const INK_2: Color = 0xccf2f2f2;
const FILL: Color = 0xbd2c2c2c;
const LINE: Color = 0x14ffffff;
const CARD: Color = 0x0fffffff;
const ACCENT: Color = 0xffdfaa75;

enum Kind {
    App {
        path: String,
        name: String,
        open: u32,
    },
    Separator,
    Clock,
    System,
}

impl Kind {
    fn width(&self) -> f32 {
        match self {
            Kind::App { .. } => TILE,
            Kind::Separator => TILE / 2.0,
            Kind::Clock | Kind::System => 106.0,
        }
    }
}

struct Tile {
    kind: Kind,
    /// Left edge inside the window, at rest.
    x: f32,
    visual: SpriteVisual,
    surface: CompositionDrawingSurface,
}

struct Bar {
    hwnd: HWND,
    paint: Paint,
    _target: DesktopWindowTarget,
    _queue: DispatcherQueueController,
    ease: CompositionEasingFunction,
    tiles: Vec<Tile>,
    root: ContainerVisual,
    hint: Option<SpriteVisual>,
    over: Option<usize>,
    said: String,
}

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

fn pins() -> Vec<Kind> {
    let app = |name: &str, path: &str, open| Kind::App {
        path: path.into(),
        name: name.into(),
        open,
    };
    vec![
        app("Explorer", "C:\\Windows\\explorer.exe", 2),
        app("Notepad", "C:\\Windows\\System32\\notepad.exe", 1),
        app("Paint", "C:\\Windows\\System32\\mspaint.exe", 0),
        app("Registry Editor", "C:\\Windows\\regedit.exe", 0),
        app("Task Manager", "C:\\Windows\\System32\\Taskmgr.exe", 0),
        app("Character Map", "C:\\Windows\\System32\\charmap.exe", 0),
        Kind::Separator,
        Kind::Clock,
        Kind::System,
    ]
}

fn clock() -> (String, String) {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let now = unsafe { GetLocalTime() };
    let half = if now.wHour < 12 { "AM" } else { "PM" };
    let hour = (now.wHour + 11) % 12 + 1;
    (
        format!("{hour:02}:{:02} {half}", now.wMinute),
        format!(
            "{}, {} {}",
            DAYS[now.wDayOfWeek as usize % 7],
            MONTHS[(now.wMonth as usize + 11) % 12],
            now.wDay
        ),
    )
}

fn memory() -> u32 {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let _ = unsafe { GlobalMemoryStatusEx(&mut status) };
    status.dwMemoryLoad
}

impl Bar {
    fn new(hwnd: HWND, dpi: f32, queue: DispatcherQueueController, size: [f32; 2]) -> Result<Self> {
        let paint = Paint::new(dpi)?;
        let compositor = &paint.compositor;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true)? };
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let ease = compositor
            .CreateCubicBezierEasingFunction(Vector2::new(0.16, 1.0), Vector2::new(0.3, 1.0))?
            .cast()?;
        let mut bar = Self {
            hwnd,
            _target: target,
            _queue: queue,
            ease,
            tiles: Vec::new(),
            root,
            hint: None,
            over: None,
            said: String::new(),
            paint,
        };
        bar.ground(size)?;
        let mut x = ROOM[0] + PAD[0];
        for kind in pins() {
            let width = kind.width();
            let (visual, surface) = bar.paint.picture(width, TILE + 8.0)?;
            bar.place(&visual, [x, ROOM[1] + PAD[1]])?;
            bar.root.Children()?.InsertAtTop(&visual)?;
            bar.tiles.push(Tile {
                kind,
                x,
                visual,
                surface,
            });
            x += width + GAP;
        }
        for at in 0..bar.tiles.len() {
            bar.draw_tile(at)?;
        }
        Ok(bar)
    }

    fn px(&self, units: f32) -> f32 {
        units * self.paint.dpi
    }

    fn place(&self, visual: &SpriteVisual, at: [f32; 2]) -> Result<()> {
        visual.SetOffset(Vector3::new(
            self.px(at[0]).round(),
            self.px(at[1]).round(),
            0.0,
        ))
    }

    /// What is behind, blurred by Windows, and the fill and the outline on it.
    fn ground(&self, size: [f32; 2]) -> Result<()> {
        let compositor = &self.paint.compositor;
        let [w, h] = [size[0] - ROOM[0] * 2.0, size[1] - ROOM[1] - BELOW];
        let on = BOOL(1);
        let glass = unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                &on as *const _ as *const c_void,
                size_of::<BOOL>() as u32,
            )
        };
        if glass.is_ok() {
            let blur = compositor.CreateSpriteVisual()?;
            blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            blur.SetSize(Vector2::new(self.px(w), self.px(h)))?;
            let shape = compositor.CreateRoundedRectangleGeometry()?;
            shape.SetSize(Vector2::new(self.px(w), self.px(h)))?;
            shape.SetCornerRadius(Vector2::new(self.px(RADIUS), self.px(RADIUS)))?;
            blur.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
            self.place(&blur, ROOM)?;
            self.root.Children()?.InsertAtBottom(&blur)?;
        }
        let (fill, surface) = self.paint.picture(w, h)?;
        self.paint.draw(&surface, |pen| {
            pen.round([0.0, 0.0, w, h], RADIUS, FILL, LINE)
        })?;
        self.place(&fill, ROOM)?;
        self.root.Children()?.InsertAtTop(&fill)
    }

    fn draw_tile(&self, at: usize) -> Result<()> {
        let tile = &self.tiles[at];
        let width = tile.kind.width();
        self.paint.draw(&tile.surface, |pen| match &tile.kind {
            Kind::App { path, open, .. } => {
                let edge = (TILE - ICON) / 2.0;
                // Drawn for the size it grows to, so it stays sharp.
                let large = self.px(ICON * ZOOM).ceil() as i32;
                if let Ok(icon) = Icon::of(path, large) {
                    pen.icon(&icon, [edge, edge, ICON, ICON])?;
                }
                for dot in 0..*open {
                    let wide = *open as f32 * 6.0 + (*open as f32 - 1.0) * 2.0;
                    let x = (TILE - wide) / 2.0 + dot as f32 * 8.0;
                    pen.round([x, TILE + 2.0, 6.0, 3.0], 1.5, ACCENT, 0)?;
                }
                Ok(())
            }
            Kind::Separator => pen.round([width / 2.0 - 0.5, 18.0, 1.0, 12.0], 0.5, 0x40ffffff, 0),
            Kind::Clock => {
                let (time, date) = clock();
                pen.round([0.0, 0.0, width, TILE], 12.0, CARD, LINE)?;
                pen.words(&time, [6.0, 6.0, width, 22.0], 19.2, 700, INK, Align::Left)?;
                pen.words(
                    &date,
                    [6.0, 28.0, width, 13.0],
                    9.6,
                    600,
                    INK_2,
                    Align::Left,
                )
            }
            Kind::System => {
                pen.round([0.0, 0.0, width, TILE], 12.0, CARD, LINE)?;
                let used = memory();
                let rings = [(27.0, 33, 0xff0078d4_u32), (80.0, used, 0xff8764b8)];
                for (x, percent, color) in rings {
                    let center = Vector2::new(x, TILE / 2.0);
                    pen.ring(center, 16.5, percent as f32 / 100.0, [color, 0x24ffffff])?;
                    pen.words(
                        &percent.to_string(),
                        [x - 16.0, 14.0, 32.0, 20.0],
                        11.0,
                        700,
                        INK,
                        Align::Center,
                    )?;
                }
                Ok(())
            }
        })
    }

    /// Something that changes by itself did.
    fn tick(&mut self) {
        let said = format!("{:?} {}", clock(), memory());
        if said == self.said {
            return;
        }
        self.said = said;
        for at in 0..self.tiles.len() {
            if matches!(self.tiles[at].kind, Kind::Clock | Kind::System) {
                let _ = self.draw_tile(at);
            }
        }
    }

    fn move_to(&self, visual: &SpriteVisual, what: &HSTRING, to: Vector3) -> Result<()> {
        let animation = self.paint.compositor.CreateVector3KeyFrameAnimation()?;
        animation.InsertKeyFrameWithEasingFunction(1.0, to, &self.ease)?;
        animation.SetDuration(Duration::from_millis(180).into())?;
        visual.StartAnimation(what, &animation)
    }

    /// The wave: icons near the pointer grow and their neighbours step aside,
    /// so the one under it stays put (src/dock/magnify.js).
    fn wave(&mut self, pointer: Option<f32>) -> Result<()> {
        let grows = |tile: &Tile| matches!(tile.kind, Kind::App { .. });
        let center = |tile: &Tile| tile.x + tile.kind.width() / 2.0;
        let near: Vec<f32> = self
            .tiles
            .iter()
            .map(|tile| match pointer {
                Some(x) if grows(tile) => {
                    (1.0 - ((center(tile) - x).abs() / (TILE * 2.0)).powi(2)).max(0.0)
                }
                _ => 0.0,
            })
            .collect();
        let grown = |x: f32| -> f32 {
            self.tiles
                .iter()
                .zip(&near)
                .map(|(tile, near)| {
                    let size = tile.kind.width();
                    let before = ((x - center(tile)) / size + 0.5).clamp(0.0, 1.0);
                    (ZOOM - 1.0) * near * size * before
                })
                .sum()
        };
        let origin = pointer.map_or(0.0, grown);
        for (tile, &near) in self.tiles.iter().zip(&near) {
            let scale = 1.0 + (ZOOM - 1.0) * near;
            let push = if near > 0.0 {
                (grown(center(tile)) - origin) * 0.8 * near
            } else {
                0.0
            };
            let size = [self.px(tile.kind.width()), self.px(TILE)];
            // It grows from the bar's edge, not from its middle.
            tile.visual
                .SetCenterPoint(Vector3::new(size[0] / 2.0, size[1], 0.0))?;
            self.move_to(&tile.visual, h!("Scale"), Vector3::new(scale, scale, 1.0))?;
            let at = Vector3::new(
                self.px(tile.x + push),
                self.px(ROOM[1] + PAD[1] - near * 5.0),
                0.0,
            );
            self.move_to(&tile.visual, h!("Offset"), at)?;
        }
        let over = pointer.and_then(|x| {
            self.tiles
                .iter()
                .position(|tile| grows(tile) && x >= tile.x && x < tile.x + TILE)
        });
        if over != self.over {
            self.over = over;
            self.name(over)?;
        }
        Ok(())
    }

    /// The name of what is under the pointer, above it.
    fn name(&mut self, over: Option<usize>) -> Result<()> {
        if let Some(old) = self.hint.take() {
            self.root.Children()?.Remove(&old)?;
        }
        let Some(tile) = over.map(|at| &self.tiles[at]) else {
            return Ok(());
        };
        let Kind::App { name, .. } = &tile.kind else {
            return Ok(());
        };
        let width = name.chars().count() as f32 * 6.4 + 22.0;
        let (visual, surface) = self.paint.picture(width, 26.0)?;
        self.paint.draw(&surface, |pen| {
            pen.round([0.0, 0.0, width, 26.0], 6.0, 0xf52b2b2b, 0x1fffffff)?;
            pen.words(name, [0.0, 0.0, width, 25.0], 12.0, 400, INK, Align::Center)
        })?;
        self.place(&visual, [tile.x + TILE / 2.0 - width / 2.0, ROOM[1] - 40.0])?;
        self.root.Children()?.InsertAtTop(&visual)?;
        self.hint = Some(visual);
        Ok(())
    }

    fn open(&self) {
        let Some(Kind::App { path, .. }) = self.over.map(|at| &self.tiles[at].kind) else {
            return;
        };
        let path = HSTRING::from(path.as_str());
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(path.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            );
        }
    }
}

unsafe extern "system" fn message(hwnd: HWND, kind: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let with = |act: &mut dyn FnMut(&mut Bar)| {
        BAR.with(|bar| {
            if let Ok(mut bar) = bar.try_borrow_mut() {
                if let Some(bar) = bar.as_mut() {
                    act(bar);
                }
            }
        });
    };
    match kind {
        WM_MOUSEMOVE => {
            let x = f32::from(lp.0 as i16);
            with(&mut |bar| {
                let x = x / bar.paint.dpi;
                let _ = bar.wave(Some(x));
            });
            let mut leave = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut leave);
        }
        WM_MOUSELEAVE => with(&mut |bar| {
            let _ = bar.wave(None);
        }),
        WM_LBUTTONUP => with(&mut |bar| bar.open()),
        WM_TIMER => with(&mut |bar| bar.tick()),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, kind, wp, lp),
    }
    LRESULT(0)
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // The compositor needs one on its thread; the loop below pumps it.
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?;
        let dpi = GetDpiForSystem() as f32 / 96.0;
        let widths: Vec<f32> = pins().iter().map(Kind::width).collect();
        let bar = widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32 + PAD[0] * 2.0;
        let size = [bar + ROOM[0] * 2.0, TILE + PAD[1] * 2.0 + ROOM[1] + BELOW];
        let [width, height] = size.map(|units| (units * dpi).ceil() as i32);
        let mut area = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut area as *mut _ as *mut c_void),
            Default::default(),
        )?;
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(message),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("BookiNativeDock"),
            ..Default::default()
        };
        RegisterClassW(&class);
        // Trying how the room around the bar lets clicks through.
        let way = std::env::var("BOOKI_WAY").unwrap_or_default();
        let through = if way == "layered" {
            WS_EX_LAYERED | WS_EX_TRANSPARENT
        } else {
            WINDOW_EX_STYLE::default()
        };
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | through,
            w!("BookiNativeDock"),
            w!("Booki, drawn by Rust"),
            WS_POPUP,
            (area.left + area.right - width) / 2,
            area.bottom - height,
            width,
            height,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        if way == "layered" {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        }
        if way == "region" {
            let [left, top] = ROOM.map(|units| (units * dpi) as i32);
            let bottom = height - (BELOW * dpi) as i32;
            let shape = CreateRectRgn(left, top, width - left, bottom);
            SetWindowRgn(hwnd, Some(shape), true);
        }
        let mut made = Bar::new(hwnd, dpi, queue, size)?;
        if !way.is_empty() {
            made.wave(Some(ROOM[0] + PAD[0] + (TILE + GAP) * 2.0 + TILE / 2.0))?;
        }
        BAR.with(|bar| *bar.borrow_mut() = Some(made));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), 1, 1000, None);
        let mut next = MSG::default();
        while GetMessageW(&mut next, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&next);
            DispatchMessageW(&next);
        }
        BAR.with(|bar| bar.borrow_mut().take());
    }
    Ok(())
}
