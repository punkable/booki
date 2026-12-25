//! The notch at rest. Resting on it opens its card (peek.rs), over it.
use super::draw::centered;
use super::hands::{self, Hand, Hands};
use super::paint::{Corner, Paint, Pixels, Type};
use super::pill::{Glance, Presence, Shape, Sight};
use super::screen::make_window;
use super::skin::{Back, Skin, Tint};
use super::words::words;
use crate::host::AppHandle;
use crate::{native_text, win};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows_numerics::Vector2;

const PAD: f32 = 6.0;

/// What the bar has to do about it.
pub(super) enum Wish {
    /// The dock was asked for.
    Dock,
    /// The pointer alone brings it.
    Beckon,
    Menu,
    Card,
    /// Files came over it, or went.
    Files(bool),
    /// It was left at an edge of the screen.
    Edge(&'static str),
}

struct Press {
    from: [i32; 2],
    moved: bool,
}

pub(super) struct Notch {
    window: HWND,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    surface: Option<(CompositionDrawingSurface, [f32; 2])>,
    pub hands: Hands,
    pub sight: Sight,
    /// The dock is tucked: the notch stands for it.
    pub duty: bool,
    /// It is shown while its look is being chosen.
    preview: Option<Instant>,
    /// Its card is on it.
    covered: bool,
    scale: f32,
    frame: [f32; 4],
    edge: String,
    /// As it is painted now: width, height, opacity, how far into its edge.
    now: [f32; 4],
    over: bool,
    rests_at: Option<Instant>,
    press: Option<Press>,
    beat: Instant,
    painted: Option<(Glance, i64)>,
    dirty: bool,
}

impl Notch {
    pub(super) fn new(app: &AppHandle, paint: &Paint) -> Result<Self> {
        let window = make_window()?;
        let interop: ICompositorDesktopInterop = paint.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(window, true)? };
        let visual = paint.compositor.CreateSpriteVisual()?;
        target.SetRoot(&visual)?;
        Ok(Self {
            window,
            _target: target,
            visual,
            surface: None,
            hands: Hands::new(app, true)?,
            sight: Sight::default(),
            duty: false,
            preview: None,
            covered: false,
            scale: 1.0,
            frame: [0.0; 4],
            edge: "bottom".into(),
            now: [0.0, 0.0, 0.0, 1.0],
            over: false,
            rests_at: None,
            press: None,
            beat: Instant::now(),
            painted: None,
            dirty: true,
        })
    }

    pub(super) fn window(&self) -> HWND {
        self.window
    }

    fn wanted(&self) -> bool {
        self.duty || self.preview.is_some()
    }

    /// Where it is on the screen, while it is there.
    pub(super) fn place(&self) -> Option<[f32; 4]> {
        self.shows().then_some(self.frame)
    }

    pub(super) fn shows(&self) -> bool {
        self.wanted()
    }

    /// On the screen or off it, and where.
    pub(super) fn settle(&mut self, app: &AppHandle, edge: &str) {
        self.dirty = true;
        if !self.shows() {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            self.hands.hide();
            self.over = false;
            self.rests_at = None;
            crate::bar::set_notch(0);
            return;
        }
        let Some((frame, scale)) = crate::notch_window::frame(app, edge) else {
            return;
        };
        self.edge = edge.into();
        self.scale = scale as f32;
        self.frame = frame.map(|side| side as f32);
        let [x, y, w, h] = frame;
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how) };
        crate::bar::set_notch(self.window.0 as isize);
        self.reach();
    }

    /// To its place, if it is another one now: it goes and comes, as it does
    /// when the dock leaves.
    pub(super) fn moves(&mut self, app: &AppHandle, edge: &str) {
        let was = self.frame;
        let next = crate::notch_window::frame(app, edge);
        if next.is_some_and(|(frame, _)| frame.map(|side| side as f32) != was) {
            self.now = [0.0, 0.0, 0.0, 0.0];
            self.settle(app, edge);
        }
    }

    /// Where the pill is on the screen, or will be when the dock leaves, in
    /// pixels. None when there it is not to be seen.
    pub(super) fn body(&self, app: &AppHandle, edge: &str, paint: &Paint) -> Option<[f32; 4]> {
        let (now, clock) = (Instant::now(), crate::clock::now_ms());
        let on_screen = |frame: [f32; 4], scale: f32, [x, y, w, h]: [f32; 4]| {
            let at = [frame[0] + x * scale, frame[1] + y * scale];
            [at[0], at[1], w * scale, h * scale]
        };
        if self.shows() && self.now[2] > 0.3 && self.now[3] < 0.1 {
            return Some(on_screen(self.frame, self.scale, self.pill()));
        }
        if self.shows() || matches!(self.sight.presence(now), Presence::Away) {
            return None;
        }
        let (frame, scale) = crate::notch_window::frame(app, edge)?;
        let said = self.sight.glance(now, clock);
        let size = self.size(said.map(|said| self.said_width(paint, &said)));
        let (frame, scale) = (frame.map(|side| side as f32), scale as f32);
        let pill = self.pill_of([frame[2] / scale, frame[3] / scale], size, edge);
        Some(on_screen(frame, scale, pill))
    }

    /// The pill as a body that its card comes out of, with what it says.
    pub(super) fn as_body(&self, paint: &Paint) -> Option<super::panel::Body> {
        if !self.shows() || self.now[0] <= 0.0 {
            return None;
        }
        let [x, y, w, h] = self.pill();
        let (left, top) = (self.frame[0], self.frame[1]);
        let place = |[x, y, w, h]: [f32; 4]| {
            let scale = self.scale;
            [left + x * scale, top + y * scale, w * scale, h * scale]
        };
        let glance = self.painted.as_ref().map(|(glance, _)| glance);
        let has = glance.filter(|one| !Self::said(one).is_empty()).map(|one| {
            let wide = self.said_width(paint, one);
            let mark = Self::mark_width(one) + 6.0;
            let at = [x + (w - wide) / 2.0 + mark, y, wide - mark + 2.0, h];
            let look = super::sheet::Look::Words {
                size: 11.5,
                bold: true,
                quiet: false,
                middle: false,
            };
            super::grow::Was {
                cell: super::sheet::Cell::new(at, look, Self::said(one)),
                at: place(at),
                much: 1.0,
            }
        });
        Some(super::panel::Body {
            at: place([x, y, w, h]),
            round: w.min(h) / 2.0 * self.scale,
            has: has.into_iter().collect(),
            melts: false,
        })
    }

    /// `at_once`: the dock has just become it, and there is nothing to fade.
    pub(super) fn stand(&mut self, app: &AppHandle, duty: bool, edge: &str, at_once: bool) {
        if duty && !self.duty {
            // It fades in where it is, already in its size.
            self.now = [0.0, 0.0, f32::from(u8::from(at_once)), 0.0];
            let window = self.window.0 as isize;
            self.sight.near(false, Instant::now());
            self.duty = true;
            self.settle(app, edge);
            self.sight.screen = crate::watch::screen::Screen::on(window);
        }
        self.duty = duty;
        if !duty {
            self.press = None;
        }
        self.settle(app, edge);
    }

    pub(super) fn preview(&mut self, app: &AppHandle, edge: &str) {
        self.preview = Some(Instant::now() + Duration::from_millis(2800));
        self.settle(app, edge);
    }

    /// Its card is over it, or not any more.
    pub(super) fn covered(&mut self, covered: bool) {
        self.covered = covered;
        self.dirty = true;
        let opacity = if covered { 0.0 } else { self.now[2] };
        let _ = self.visual.SetOpacity(opacity);
    }

    pub(super) fn frame(&self) -> [f32; 4] {
        self.frame
    }

    // ───────────────────────────── The hand ─────────────────────────────

    /// The painted pill in its window: along, across, and its size.
    fn pill(&self) -> [f32; 4] {
        let [_, _, fw, fh] = self.frame.map(|side| side / self.scale);
        let [w, h, _, _] = self.now;
        self.pill_of([fw, fh], [w, h], &self.edge)
    }

    fn pill_of(&self, [fw, fh]: [f32; 2], [w, h]: [f32; 2], edge: &str) -> [f32; 4] {
        let pad = if self.sight.shape == Shape::Tab {
            0.0
        } else {
            PAD
        };
        let (x, y) = match edge {
            "top" => ((fw - w) / 2.0, pad),
            "left" => (pad, (fh - h) / 2.0),
            "right" => (fw - w - pad, (fh - h) / 2.0),
            _ => ((fw - w) / 2.0, fh - h - pad),
        };
        [x, y, w, h]
    }

    fn reach(&self) {
        if !self.shows() || self.now[2] < 0.05 {
            self.hands.hide();
            return;
        }
        let [x, y, w, h] = self.pill();
        // A pixel more all around: it is thin.
        let place = [
            self.frame[0] + (x - 1.0) * self.scale,
            self.frame[1] + (y - 1.0) * self.scale,
            (w + 2.0) * self.scale,
            (h + 2.0) * self.scale,
        ];
        self.hands.place(place, true);
        use super::aloud::{tell, Item, Scene, Whole};
        let words = words(native_text::current());
        let said = self.painted.as_ref().map(|(glance, _)| Self::said(glance));
        let item = Item {
            name: words.get("notch.show").into(),
            detail: said.unwrap_or_default(),
            role: super::sheet::Role::Button,
            at: place,
            acts: true,
            ..Default::default()
        };
        let scene = Scene {
            name: "Booki".into(),
            whole: Whole::Bar,
            at: place,
            items: vec![item],
            focus: None,
        };
        tell(self.hands.window, scene);
    }

    pub(super) fn hear(&mut self, app: &AppHandle, delay: Duration) -> Vec<Wish> {
        let mut wishes = Vec::new();
        for hand in hands::done(self.hands.window) {
            let now = Instant::now();
            match hand {
                Hand::Moved => {
                    if self.press.is_some() {
                        self.drag();
                    } else if !self.over {
                        self.over = true;
                        self.dirty = true;
                        let clock = crate::clock::now_ms();
                        let wait = if self.sight.hover {
                            Some(delay)
                        } else if self.sight.opens(now, clock) {
                            crate::notch_manners::waits(&self.sight.place, self.sight.screen)
                        } else {
                            None
                        };
                        self.rests_at = wait.map(|wait| now + wait);
                    }
                }
                Hand::Left if self.press.is_none() => {
                    self.over = false;
                    self.rests_at = None;
                    self.dirty = true;
                }
                Hand::Down | Hand::Twice => {
                    self.rests_at = None;
                    let from = super::acts::pointer_at().unwrap_or_default();
                    self.press = Some(Press { from, moved: false });
                    self.dirty = true;
                }
                Hand::Up(_) => {
                    self.dirty = true;
                    match self.press.take() {
                        Some(press) if press.moved => wishes.push(Wish::Edge(self.nearest())),
                        Some(_) => wishes.push(Wish::Dock),
                        None => {}
                    }
                }
                Hand::Lost => {
                    if self.press.take().is_some_and(|press| press.moved) {
                        let edge = self.edge.clone();
                        self.settle(app, &edge);
                    }
                }
                Hand::Menu => wishes.push(Wish::Menu),
                Hand::Use(_) => wishes.push(Wish::Dock),
                Hand::Files(over) => wishes.push(Wish::Files(over)),
                _ => {}
            }
        }
        wishes
    }

    /// It follows the hand; letting go near an edge moves the dock there.
    fn drag(&mut self) {
        let (Some(press), Some([x, y])) = (&mut self.press, super::acts::pointer_at()) else {
            return;
        };
        let away = f64::from(x - press.from[0]).hypot(f64::from(y - press.from[1]));
        if !press.moved && away < 6.0 {
            return;
        }
        press.moved = true;
        let [_, _, w, h] = self.frame;
        let pill = self.pill().map(|side| side * self.scale);
        let left = x - (pill[0] + pill[2] / 2.0) as i32;
        let top = y - (pill[1] + pill[3] / 2.0) as i32;
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let on_top = Some(HWND_TOPMOST);
        let _ = unsafe { SetWindowPos(self.window, on_top, left, top, w as i32, h as i32, how) };
    }

    fn nearest(&self) -> &'static str {
        let Some([x, y]) = super::acts::pointer_at() else {
            return "bottom";
        };
        let (left, top, right, bottom) = win::screen_rect(self.window.0 as isize);
        [
            ("top", y - top),
            ("bottom", bottom - y),
            ("left", x - left),
            ("right", right - x),
        ]
        .into_iter()
        .min_by_key(|(_, away)| *away)
        .map_or("bottom", |(edge, _)| edge)
    }

    /// What was due by now.
    pub(super) fn due(&mut self, app: &AppHandle, now: Instant) -> Option<Wish> {
        if self.preview.take_if(|until| now >= *until).is_some() {
            let edge = self.edge.clone();
            self.settle(app, &edge);
        }
        if self.rests_at.take_if(|at| now >= *at).is_some() && self.over {
            if self.sight.hover {
                return Some(Wish::Beckon);
            }
            return Some(Wish::Card);
        }
        None
    }

    pub(super) fn next(&self) -> Option<Instant> {
        let now = Instant::now();
        let clock = crate::clock::now_ms();
        let mut all = vec![self.preview, self.rests_at];
        if self.shows() {
            all.push(self.sight.next(now, clock));
            if let Some(ticks) = self.painted.as_ref().and_then(|(glance, _)| glance.ticks()) {
                all.push(Some(self.beat + ticks));
            }
        }
        all.into_iter().flatten().min()
    }

    pub(super) fn waits_to_be_painted(&self) -> bool {
        self.dirty && self.shows()
    }

    /// Something it shows may be different.
    pub(super) fn touch(&mut self) {
        self.dirty = true;
    }

    // ───────────────────────────── The paint ─────────────────────────────

    /// One frame. True when nothing moves any more.
    pub(super) fn step(
        &mut self,
        paint: &Paint,
        skin: &Skin,
        cover: Option<Rc<Pixels>>,
        dt: f32,
        calm: bool,
    ) -> bool {
        if !self.shows() {
            return true;
        }
        let (now, clock) = (Instant::now(), crate::clock::now_ms());
        let glance = self.sight.glance(now, clock);
        let presence = self.sight.presence(now);
        let ticks = glance.as_ref().and_then(Glance::ticks);
        let beats = ticks.is_some_and(|ticks| now >= self.beat + ticks);
        let next = glance.clone().map(|glance| (glance, clock / 1000));
        let changed = next.as_ref().map(|(glance, _)| glance)
            != self.painted.as_ref().map(|(glance, _)| glance);
        let said = glance
            .as_ref()
            .map_or(0.0, |glance| self.said_width(paint, glance));
        let mut want = self.size(glance.is_some().then_some(said));
        let mut seen = 1.0;
        match presence {
            Presence::Here => {
                if self.over && self.press.is_none() && glance.is_none() {
                    let grown = if self.sight.wide {
                        [1.18, 1.3]
                    } else {
                        [1.3, 1.18]
                    };
                    want = [want[0] * grown[0], want[1] * grown[1]];
                }
            }
            Presence::Slim => {
                want = want.map(|side| side * 0.82);
                seen = 0.6;
            }
            Presence::Away => seen = 0.0,
        }
        let away = f32::from(u8::from(presence == Presence::Away));
        let wanted = [want[0], want[1], seen, away];
        let first = self.now[0] == 0.0;
        let close = if calm { 1.0 } else { 1.0 - (-dt / 0.07).exp() };
        let mut rests = true;
        for (at, (value, want)) in self.now.iter_mut().zip(wanted).enumerate() {
            let near = if at < 2 { 0.2 } else { 0.01 };
            if (first && at != 2) || (want - *value).abs() < near {
                *value = want;
            } else {
                *value += (want - *value) * close;
                rests = false;
            }
        }
        if rests && !changed && !beats && !self.dirty {
            return true;
        }
        if beats || changed {
            self.beat = now;
        }
        self.painted = next;
        self.dirty = false;
        if let Err(error) = self.paint(paint, skin, glance.as_ref(), cover) {
            log::debug!("notch: {error}");
        }
        self.reach();
        rests
    }

    /// The pill at rest, or as wide as what it says.
    fn size(&self, said: Option<f32>) -> [f32; 2] {
        if let Some(said) = said {
            return [(said + 24.0).clamp(56.0, 200.0).ceil(), 24.0];
        }
        let long = match self.sight.shape {
            Shape::Tab => [112.0, 12.0],
            Shape::Capsule => [128.0, 16.0],
            Shape::Dot => [18.0, 18.0],
        };
        if self.sight.wide {
            long
        } else {
            [long[1], long[0]]
        }
    }

    /// The words of what it shows.
    fn said(glance: &Glance) -> String {
        let words = words(native_text::current());
        match glance {
            Glance::Volume { muted: true, .. } => words.get("notch.muted").into(),
            Glance::Volume { level, .. } | Glance::Charging(level) | Glance::Battery(level) => {
                format!("{}%", level.round())
            }
            Glance::Capture { names, .. } => names.clone(),
            Glance::Song(_) => String::new(),
            Glance::Timer { left, .. } => format!("{}:{:02}", left / 60, left % 60),
            Glance::Download { failed: true, .. } => words.get("dl.failed").into(),
            Glance::Download {
                percent: Some(part),
                ..
            } => format!("{}%", part.round()),
            Glance::Download { .. } => "…".into(),
            Glance::Done => words.get("notch.focusDone").into(),
            Glance::Tray(count) => count.to_string(),
        }
    }

    const TYPE: Type = Type::new(11.5, 600).display();

    /// The mark before the words is this wide.
    fn mark_width(glance: &Glance) -> f32 {
        match glance {
            Glance::Song(_) => 14.0,
            Glance::Done | Glance::Battery(_) | Glance::Charging(_) => 6.0,
            _ => 13.0,
        }
    }

    fn said_width(&self, paint: &Paint, glance: &Glance) -> f32 {
        let rest = match glance {
            // Three bars that dance.
            Glance::Song(_) => 10.0,
            _ => paint.measure(&Self::said(glance), Self::TYPE, 160.0)[0].min(160.0),
        };
        Self::mark_width(glance) + 6.0 + rest
    }

    fn paint(
        &mut self,
        paint: &Paint,
        skin: &Skin,
        glance: Option<&Glance>,
        cover: Option<Rc<Pixels>>,
    ) -> Result<()> {
        let size = [self.frame[2], self.frame[3]];
        if self.surface.as_ref().map(|(_, had)| *had) != Some(size) {
            let surface = paint.surface(size)?;
            let brush = paint.compositor.CreateSurfaceBrushWithSurface(&surface)?;
            self.visual.SetBrush(&brush)?;
            self.visual.SetSize(Vector2::new(size[0], size[1]))?;
            self.surface = Some((surface, size));
        }
        let Some((surface, _)) = &self.surface else {
            return Ok(());
        };
        self.visual
            .SetOpacity(if self.covered { 0.0 } else { self.now[2] })?;
        let [x, y, w, h] = self.pill();
        // Out of the way, it goes into its edge.
        let into = self.now[3] * 0.7;
        let [x, y] = match self.edge.as_str() {
            "top" => [x, y - h * into],
            "left" => [x - w * into, y],
            "right" => [x + w * into, y],
            _ => [x, y + h * into],
        };
        let whole = [x, y, w, h];
        let ink = |alpha: f32| (skin.ink, alpha);
        let fill = (skin.fill.0, skin.fill.1.max(0.94));
        let tint: Tint = match glance {
            Some(Glance::Battery(_) | Glance::Download { failed: true, .. }) => {
                ([229, 72, 77], 1.0)
            }
            Some(Glance::Charging(_) | Glance::Capture { camera: true, .. }) => {
                ([63, 169, 95], 1.0)
            }
            Some(Glance::Capture { .. }) => ([232, 163, 23], 1.0),
            _ => (skin.mark, 1.0),
        };
        let (shape, edge) = (self.sight.shape, self.edge.as_str());
        let capturing = self.sight.capturing();
        let (quiet, wide) = (self.sight.quiet, self.sight.wide);
        let beat = crate::clock::now_ms() as f32 / 1000.0;
        paint.draw(surface, self.scale, |pen| {
            // A tab goes on past its edge, so only its other corners are round.
            let radius = match shape {
                Shape::Tab => 11.0_f32.min(w.max(h) / 2.0),
                _ => w.min(h) / 2.0,
            };
            let plate = match (shape, edge) {
                (Shape::Tab, "top") => [x, y - radius * 2.0, w, h + radius * 2.0],
                (Shape::Tab, "left") => [x - radius * 2.0, y, w + radius * 2.0, h],
                (Shape::Tab, "right") => [x, y, w + radius * 2.0, h],
                (Shape::Tab, _) => [x, y, w, h + radius * 2.0],
                _ => whole,
            };
            if shape != Shape::Tab {
                pen.shadow(plate, radius, [1.0, 1.5], ([0; 3], 0.2))?;
            }
            pen.plate(plate, Corner::Round(radius), fill)?;
            pen.line(plate, Corner::Round(radius), 1.0, skin.line)?;
            if shape == Shape::Tab && edge == "bottom" && skin.back != Back::Nothing {
                // Two small curves make it part of the taskbar.
                pen.fillet([x + 1.0, y + h], 9.0, -1.0, fill)?;
                pen.fillet([x + w - 1.0, y + h], 9.0, 1.0, fill)?;
            }
            if quiet && glance.is_none() {
                match shape {
                    Shape::Tab if wide => {
                        let at = [x + w - 16.0, y + h / 2.0 - 4.5, 9.0, 9.0];
                        pen.glyph("moon", at, ink(0.55))?;
                    }
                    // It does not fit on the round one: a line says it.
                    Shape::Dot => pen.line(whole, Corner::Round(radius), 1.0, ink(0.32))?,
                    _ => {}
                }
            }
            let Some(glance) = glance else {
                if shape == Shape::Dot {
                    pen.plate(centered(whole, 6.0), Corner::Round(3.0), ink(0.7))?;
                }
                if let Some(camera) = capturing {
                    let dot = if camera {
                        [63, 169, 95]
                    } else {
                        [232, 163, 23]
                    };
                    let [left, top] = match shape {
                        Shape::Dot => [x + w - 6.0, y + 3.0],
                        _ if wide => [x + 9.0, y + h / 2.0 - 2.5],
                        _ => [x + w / 2.0 - 2.5, y + 9.0],
                    };
                    pen.plate([left, top, 5.0, 5.0], Corner::Round(2.5), (dot, 1.0))?;
                }
                return Ok(());
            };
            let mark = Self::mark_width(glance);
            let said = Self::said(glance);
            let words = match glance {
                Glance::Song(_) => 10.0,
                _ => (w - 24.0 - mark - 6.0).max(0.0),
            };
            let from = x + (w - mark - 6.0 - words) / 2.0;
            let middle = y + h / 2.0;
            let place = [from, middle - mark / 2.0, mark, mark];
            let ring = |part: f32| {
                let center = [from + mark / 2.0, middle];
                pen.ring(center, 5.2, 2.0, part, [tint, ink(0.18)])
            };
            match glance {
                Glance::Volume { level, muted } => {
                    ring(if *muted { 0.0 } else { level / 100.0 })?;
                }
                Glance::Timer { part, .. } => ring(*part)?,
                Glance::Download {
                    percent, failed, ..
                } => ring(match percent {
                    Some(percent) => percent / 100.0,
                    None if *failed => 1.0,
                    // It says nothing of how long it is: it breathes.
                    None => 0.5 + 0.35 * (beat * 3.0).sin(),
                })?,
                Glance::Capture { camera, .. } => {
                    pen.glyph(if *camera { "camera" } else { "mic" }, place, tint)?;
                }
                Glance::Tray(_) => pen.glyph("tray", place, ink(1.0))?,
                Glance::Song(_) => {
                    match &cover {
                        Some(cover) => pen.cover(cover, place, Corner::Round(4.0))?,
                        None => pen.glyph("music", place, ink(0.8))?,
                    }
                    for bar in 0..3 {
                        let pace = [7.0, 9.0, 5.7][bar];
                        let tall = 11.0 * (0.3 + 0.7 * ((beat * pace + bar as f32).sin().abs()));
                        let left = from + mark + 6.0 + bar as f32 * 4.0;
                        let at = [left, middle - tall / 2.0, 2.0, tall];
                        pen.plate(at, Corner::Round(1.0), (skin.mark, 1.0))?;
                    }
                }
                Glance::Done | Glance::Battery(_) | Glance::Charging(_) => {
                    pen.plate(place, Corner::Round(3.0), tint)?;
                }
            }
            let room = [from + mark + 6.0, y, words + 1.0, h];
            pen.words(&said, room, Self::TYPE, ink(1.0))
        })
    }
}
