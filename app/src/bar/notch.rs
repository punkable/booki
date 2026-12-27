//! The notch at rest. Resting on it opens its card (peek.rs), over it.
use super::draw::centered;
use super::hands::{self, Hand, Hands};
use super::notes::{Tone, LINE};
use super::paint::{Corner, Paint, Pixels, Type};
use super::pill::{Glance, Presence, Shape, Sight};
use super::screen::make_window;
use super::skin::{Back, Skin, Tint};
use super::words::words;
use crate::colour::{mix, Rgb};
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

/// The longest it is by itself; its window has room for this.
const MOST: f32 = 320.0;
const AIR: f32 = 12.0;
const MARK: f32 = 16.0;
const APART: f32 = 7.0;
/// Three bars that dance.
const BARS: f32 = 10.0;
const CAMERA: Rgb = [63, 169, 95];
const MICROPHONE: Rgb = [232, 163, 23];

impl Said {
    /// For who cannot see it.
    fn told(&self) -> String {
        [self.name.as_str(), &self.value].join(" ").trim().into()
    }
}

/// What it says, all in one line.
#[derive(Clone, PartialEq, Debug)]
struct Said {
    glyph: &'static str,
    tone: Option<Rgb>,
    name: String,
    value: String,
    /// How far it is: what is behind the words goes that far.
    part: Option<f32>,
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
    /// What is said is in its place, and takes the hand.
    speaks: bool,
    /// It takes the place of the dock at once: painted so many pictures more
    /// before it is seen, or what it said last would be there for one.
    unseen: u8,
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
    pub(super) fn new(paint: &Paint) -> Result<Self> {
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
            hands: Hands::new(true)?,
            sight: Sight::default(),
            duty: false,
            preview: None,
            covered: false,
            speaks: false,
            unseen: 0,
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
    pub(super) fn settle(&mut self, edge: &str) {
        self.dirty = true;
        if !self.shows() {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            // It is not seen again before it says what it is to say by then.
            let _ = self.visual.SetOpacity(0.0);
            self.hands.hide();
            self.over = false;
            self.rests_at = None;
            crate::bar::set_notch(0);
            return;
        }
        let Some((frame, scale)) = crate::notch_window::frame(edge) else {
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
    pub(super) fn moves(&mut self, edge: &str) {
        let was = self.frame;
        let next = crate::notch_window::frame(edge);
        if next.is_some_and(|(frame, _)| frame.map(|side| side as f32) != was) {
            self.now = [0.0, 0.0, 0.0, 0.0];
            self.settle(edge);
        }
    }

    /// Where the pill is on the screen, or will be when the dock leaves, in
    /// pixels. None when there it is not to be seen.
    pub(super) fn body(&self, edge: &str, paint: &Paint) -> Option<[f32; 4]> {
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
        let (frame, scale) = crate::notch_window::frame(edge)?;
        let said = self.sight.glance(now, clock);
        let size = self.size(said.map(|said| self.said_width(paint, &said)));
        let (frame, scale) = (frame.map(|side| side as f32), scale as f32);
        let pill = self.pill_of([frame[2] / scale, frame[3] / scale], size, edge);
        Some(on_screen(frame, scale, pill))
    }

    /// `at_once`: the dock has just become it, and there is nothing to fade.
    pub(super) fn stand(&mut self, duty: bool, edge: &str, at_once: bool) {
        if duty && !self.duty {
            // It fades in where it is, already in its size.
            self.now = [0.0, 0.0, f32::from(u8::from(at_once)), 0.0];
            self.unseen = if at_once { 2 } else { 0 };
            let window = self.window.0 as isize;
            self.sight.near(false, Instant::now());
            self.duty = true;
            self.settle(edge);
            self.sight.screen = crate::watch::screen::Screen::on(window);
        }
        self.duty = duty;
        if !duty {
            self.press = None;
        }
        self.settle(edge);
    }

    pub(super) fn preview(&mut self, edge: &str) {
        self.preview = Some(Instant::now() + Duration::from_millis(2800));
        self.settle(edge);
    }

    /// How much of it is seen. Nothing while its window is away: what it said
    /// last would be there for an instant as it comes back.
    fn light(&self) -> f32 {
        match self.covered || self.unseen > 0 || !self.shows() {
            true => 0.0,
            false => self.now[2],
        }
    }

    /// Its card is over it, or not any more.
    pub(super) fn covered(&mut self, covered: bool) {
        self.covered = covered;
        self.dirty = true;
        let _ = self.visual.SetOpacity(self.light());
    }

    /// What is said is in its place, or not any more.
    pub(super) fn speaks(&mut self, speaks: bool) {
        self.speaks = speaks;
        self.covered(speaks);
        self.reach();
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
        if !self.shows() || self.speaks || self.now[2] < 0.05 {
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
            detail: said.map(|said| said.told()).unwrap_or_default(),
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

    pub(super) fn hear(&mut self, delay: Duration) -> Vec<Wish> {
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
                            crate::notch_manners::waits(self.sight.place, self.sight.screen)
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
                        self.settle(&edge);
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
    pub(super) fn due(&mut self, now: Instant) -> Option<Wish> {
        if self.preview.take_if(|until| now >= *until).is_some() {
            let edge = self.edge.clone();
            self.settle(&edge);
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
                // What it says is still to be read.
                if glance.is_none() {
                    want = want.map(|side| side * 0.82);
                }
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
        if self.unseen > 0 {
            self.unseen -= 1;
            self.dirty = true;
            rests = false;
        }
        self.reach();
        rests
    }

    /// The pill at rest, or as wide as what it says.
    fn size(&self, said: Option<f32>) -> [f32; 2] {
        if let Some(said) = said {
            // Always this high: only its length is another.
            return [said.clamp(64.0, MOST).ceil(), LINE];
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

    /// What it says of what it shows.
    fn said(glance: &Glance) -> Said {
        let words = words(native_text::current());
        let part = |level: f32| Some((level / 100.0).clamp(0.0, 1.0));
        let percent = |level: f32| format!("{}%", level.round());
        let new = |glyph, tone: Option<Tone>| Said {
            glyph,
            tone: tone.map(Tone::colour),
            name: String::new(),
            value: String::new(),
            part: None,
        };
        match glance {
            Glance::Volume { muted: true, .. } => Said {
                name: words.get("notch.muted").into(),
                ..new("volume-x", Some(Tone::News))
            },
            Glance::Volume { level, .. } => Said {
                name: words.get("w.volume").into(),
                value: percent(*level),
                part: part(*level),
                ..new("volume", Some(Tone::News))
            },
            Glance::Charging(level) => Said {
                name: words.get("notch.charging").into(),
                value: percent(*level),
                part: part(*level),
                ..new("battery", Some(Tone::Done))
            },
            Glance::Battery(level) => Said {
                name: words.get("w.battery").into(),
                value: percent(*level),
                part: part(*level),
                ..new("battery", Some(Tone::Danger))
            },
            // The colours Windows gives them.
            Glance::Capture { names, camera } => Said {
                name: names.clone(),
                tone: Some(if *camera { CAMERA } else { MICROPHONE }),
                ..new(if *camera { "camera" } else { "mic" }, None)
            },
            Glance::Song { title, .. } => Said {
                name: title.clone(),
                ..new("music", None)
            },
            Glance::Timer { left, part } => Said {
                name: format!("{}:{:02}", left / 60, left % 60),
                part: Some(*part),
                ..new("timer", Some(Tone::Yours))
            },
            Glance::Download { failed: true, .. } => Said {
                name: words.get("dl.failed").into(),
                ..new("download", Some(Tone::Danger))
            },
            Glance::Download { percent: at, .. } => Said {
                name: at.map_or("…".into(), percent),
                part: at.and_then(part),
                ..new("download", Some(Tone::News))
            },
            Glance::Done => Said {
                name: words.get("notch.focusDone").into(),
                ..new("check", Some(Tone::Done))
            },
            Glance::Tray(count) => Said {
                name: count.to_string(),
                ..new("tray", None)
            },
        }
    }

    const TYPE: Type = Type::new(12.0, 600).display();
    const VALUE: Type = Type::new(12.0, 500).display();

    fn said_width(&self, paint: &Paint, glance: &Glance) -> f32 {
        let said = Self::said(glance);
        // A clock does not change its length with every second.
        let still = |text: &str| -> String {
            let one = |c: char| if c.is_ascii_digit() { '0' } else { c };
            text.chars().map(one).collect()
        };
        let wide = |text: &str, how: Type| match text {
            "" => 0.0,
            text => paint.wide(&still(text), how).ceil() + 1.0,
        };
        let name = wide(&said.name, Self::TYPE);
        let value = wide(&said.value, Self::VALUE);
        let parts = [MARK, name, value, if glance.dances() { BARS } else { 0.0 }];
        let there = parts.iter().filter(|part| **part > 0.0).count() as f32;
        AIR * 2.0 + parts.iter().sum::<f32>() + APART * (there - 1.0)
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
        self.visual.SetOpacity(self.light())?;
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
        let said = glance.map(Self::said);
        let tone = said.as_ref().and_then(|said| said.tone);
        let tone = tone.filter(|_| !skin.strong());
        let part = if skin.dark { 0.27 } else { 0.2 };
        let fill: Tint = match tone {
            Some(tone) => (mix(skin.fill.0, tone, part), 1.0),
            None => fill,
        };
        let line: Tint = tone.map_or(skin.line, |tone| (tone, 0.42));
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
            // How far it is, along all of it.
            if let Some(said) = &said {
                let over = tone.map_or(ink(0.14), |tone| (tone, 0.3));
                let far = match (said.part, glance) {
                    (Some(part), _) => Some((part, over)),
                    // It says nothing of how long it is: it breathes.
                    (None, Some(Glance::Download { failed: false, .. })) => {
                        let much = 0.5 + 0.5 * (beat * 3.0).sin();
                        Some((1.0, (over.0, over.1 * much)))
                    }
                    _ => None,
                };
                if let Some((part, over)) = far {
                    pen.clipped([x, y, w * part, h], |pen| {
                        pen.plate(plate, Corner::Round(radius), over)
                    })?;
                }
            }
            pen.line(plate, Corner::Round(radius), 1.0, line)?;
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
                    let dot = if camera { CAMERA } else { MICROPHONE };
                    let [left, top] = match shape {
                        Shape::Dot => [x + w - 6.0, y + 3.0],
                        _ if wide => [x + 9.0, y + h / 2.0 - 2.5],
                        _ => [x + w / 2.0 - 2.5, y + 9.0],
                    };
                    pen.plate([left, top, 5.0, 5.0], Corner::Round(2.5), (dot, 1.0))?;
                }
                return Ok(());
            };
            let Some(said) = &said else {
                return Ok(());
            };
            let middle = y + h / 2.0;
            let mut left = x + AIR;
            let place = [left, middle - MARK / 2.0, MARK, MARK];
            match (&cover, glance) {
                (Some(cover), Glance::Song { .. }) => {
                    pen.cover(cover, place, Corner::Round(4.5))?;
                }
                _ => {
                    let far = if skin.dark { 0.42 } else { 0.3 };
                    let tint = tone.map_or(ink(0.85), |tone| (mix(tone, skin.ink, far), 1.0));
                    pen.glyph(said.glyph, place, tint)?;
                }
            }
            left += MARK + APART;
            let mut right = x + w - AIR;
            if glance.dances() {
                right -= BARS;
                for bar in 0..3 {
                    let pace = [7.0, 9.0, 5.7][bar];
                    let tall = 12.0 * (0.3 + 0.7 * ((beat * pace + bar as f32).sin().abs()));
                    let at = [right + bar as f32 * 4.0, middle - tall / 2.0, 2.0, tall];
                    pen.plate(at, Corner::Round(1.0), (skin.mark, 1.0))?;
                }
                right -= APART;
            }
            if !said.value.is_empty() {
                let wide = pen.wide(&said.value, Self::VALUE).ceil() + 1.0;
                right -= wide;
                pen.words(&said.value, [right, y, wide, h], Self::VALUE, ink(0.78))?;
                right -= APART;
            }
            let room = [left, y, (right - left + 1.0).max(0.0), h];
            pen.words(&said.name, room, Self::TYPE, ink(1.0))
        })
    }
}
