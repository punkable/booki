//! What the bar does when it is used: programs, music and volume.
use super::cards::{self, Style};
use super::drags::Drag;
use super::draw::{self, ROOM};
use super::hands::{self, Hand, Held};
use super::layout::Drawn;
use super::paint::Pixels;
use super::screen::{Shown, Stage, AROUND};
use super::sheet::Menu;
use super::tiles::{Face, Window};
use super::words::words;
use super::{tell, Tell};
use crate::config::PinnedApp;
use crate::host::{block_on, spawn};
use crate::{native_text, win};
use serde_json::json;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_APPS, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

const STARTS: Duration = Duration::from_secs(4);

/// Who takes an icon and misses it by this much does not take the whole bar.
const NEAR: f32 = 4.0;

/// The main button went down on something.
pub(super) struct Press {
    /// The tile, or None on the bar itself.
    pub id: Option<String>,
    pub from: [f32; 2],
    pub since: Instant,
    pub drag: Option<Drag>,
    /// The bar itself is on its way to another edge.
    pub edge: bool,
    /// Not right on a tile: a click still goes to the nearest one, but it is
    /// the bar that is dragged.
    pub beside: bool,
    /// The end of a widget is being pulled: how long it was, where on the
    /// screen it was taken and whether it has been another length since.
    pub sizes: Option<Sizes>,
    /// Its list opened with it: letting go on one of them opens that one.
    pub slides: bool,
    /// The hand left with the button up, and nobody has said yet that it was
    /// let go: since when.
    pub left: Option<Instant>,
}
#[derive(Clone, Copy)]
pub(super) struct Sizes {
    pub was: u8,
    pub from: i32,
    pub moved: bool,
}

impl Press {
    fn begins(&self) -> bool {
        // With its list open the hand is told to be lost for many reasons, and
        // right before it is let go: `hold` sees whether it was.
        let soon = self.since.elapsed() < Duration::from_millis(400);
        self.slides || (self.drag.is_none() && !self.edge && soon)
    }
}

/// Where the pointer is on the screen, or was in the click being seen to.
pub(super) fn pointer_at() -> Option<[i32; 2]> {
    if let Some(at) = hands::clicked_at() {
        return Some(at);
    }
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at).ok()? };
    Some([at.x, at.y])
}

/// What came with the pointer is seen after this long.
const SEEN: Duration = Duration::from_millis(220);
/// Two clicks are one habit when they are this close, as Windows has it.
const TWICE: Duration = Duration::from_millis(500);

impl Stage {
    fn pin(&self, id: &str) -> Option<PinnedApp> {
        self.cfg.pinned.iter().find(|pin| pin.id == id).cloned()
    }

    /// The pointer from the bar's corner, in units.
    pub(super) fn on_bar(&self) -> Option<[f32; 2]> {
        let at = pointer_at()?;
        Some([
            (at[0] as f32 - self.bar[0]) / self.scale,
            (at[1] as f32 - self.bar[1]) / self.scale,
        ])
    }

    /// The same as [along the bar's content, across].
    pub(super) fn along(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        if self.vertical() {
            [y + self.scroll, x]
        } else {
            [x + self.scroll, y]
        }
    }

    /// While something of it is used it does not go away.
    pub(super) fn see_busy(&mut self) {
        let busy = self.press.is_some() || self.dropping || self.desk.open();
        self.comings.busy(busy, Instant::now());
    }

    // ───────────────────────────── The hand ─────────────────────────────

    /// The bar has just come out under a hand that has not moved: whoever
    /// presses the notch twice does not want what is there now.
    fn was_for_notch(&self) -> bool {
        let near = |[x, y]: [i32; 2], [ox, oy]: [i32; 2]| {
            f64::from(x - ox).hypot(f64::from(y - oy)) <= f64::from(6.0 * self.scale)
        };
        self.called.is_some_and(|(from, since)| {
            since.elapsed() < TWICE && pointer_at().is_some_and(|at| near(at, from))
        })
    }

    /// The first of the two clicks of a habit has done it: the second would
    /// start a program again, put away its window or shut the folder. The
    /// buttons of a widget are pressed as many times as one likes.
    fn did_once(&self) -> bool {
        self.touched()
            .is_some_and(|at| self.button(at).is_none() && !self.gallery_open())
    }

    pub(super) fn hands(&mut self) {
        for hand in hands::done(self.hands.window) {
            let now = Instant::now();
            if matches!(
                hand,
                Hand::Down | Hand::Twice | Hand::Middle(_) | Hand::Menu
            ) {
                self.see_hand();
            }
            let presses = matches!(hand, Hand::Down | Hand::Twice | Hand::Middle(_));
            if presses && self.was_for_notch() || hand == Hand::Twice && self.did_once() {
                super::motion::told(|| format!("{hand:?} was one too many"));
                continue;
            }
            if !matches!(hand, Hand::Moved) {
                super::motion::told(|| {
                    let press = self.press.as_ref().map(|press| press.id.clone());
                    format!("{hand:?}, over {:?}, press {press:?}", self.over)
                });
            }
            match hand {
                Hand::Moved => {
                    if !self.near && self.out && self.leaves_at.is_none() {
                        self.near = true;
                        self.comings.pointer(true, now);
                        self.reach();
                    }
                    self.see_end();
                    if self.press.as_ref().is_some_and(|press| press.slides) {
                        self.hold();
                    }
                    self.wake();
                }
                Hand::Left => {
                    // A click that lost its hand ends where nobody hears of
                    // it. But that it was let go may still be on its way: all
                    // of a quick gesture comes at once, and this goes first.
                    match &mut self.press {
                        Some(press) if !hands::pressed() => {
                            press.left.get_or_insert(now);
                            self.wake();
                        }
                        Some(_) => {}
                        None => self.pointer_left(),
                    }
                }
                Hand::Down => self.down(),
                Hand::Up(held) => self.up(held),
                Hand::Twice => {
                    // The second of two clicks on a tile is a click too.
                    self.down();
                    if self.press.as_ref().is_some_and(|press| press.id.is_none()) {
                        self.press = None;
                        if self.cfg.takes("doubleEmpty") {
                            super::open_prefs(None);
                        }
                    }
                }
                Hand::Middle(held) => self.middle(held),
                // The other button in the middle of a drag: leave it as it was.
                Hand::Menu if self.press.is_some() => {
                    if self.press.as_ref().is_some_and(|press| press.edge) {
                        self.put_bar(true);
                    }
                    self.press = None;
                    self.hands.let_go();
                    self.put_back();
                }
                Hand::Menu => self.menu(self.touched(), false),
                Hand::Wheel(turned, held) => self.wheel(turned, held),
                // What was open went away with this very press.
                Hand::Lost if self.press.as_ref().is_some_and(Press::begins) => {
                    self.hands.hold();
                }
                Hand::Lost => {
                    if self.press.as_ref().is_some_and(|press| press.edge) {
                        self.press = None;
                        self.put_bar(true);
                    }
                    if self.press.take().is_some_and(|press| press.drag.is_some()) {
                        self.put_back();
                    }
                    self.see_busy();
                }
                Hand::Key(key, held) => self.key(key, held),
                Hand::Keys(true) => {
                    if self.focus.is_none() {
                        self.focus_on(self.keyed.min(self.shown.len().saturating_sub(1)));
                    }
                }
                Hand::Files(_) | Hand::Letter(_) | Hand::Away | Hand::Sized | Hand::Shut => {}
                Hand::Use(at) => self.act(at, Held::default()),
                Hand::Focus(at) => self.focus_on(at),
                Hand::Keys(false) => {
                    if let Some(at) = self.focus.take() {
                        self.keyed = at;
                        self.hint.hide();
                        self.paint_tile(at);
                    }
                }
            }
        }
    }

    /// A group that opens as a list does it as soon as it is pressed, unless
    /// this very press shut it.
    fn slide_begins(&mut self) {
        let Some(at) = self.touched().filter(|_| self.cfg.group_opens == "list") else {
            return;
        };
        let id = self.shown[at].tile.id.clone();
        let Some(pin) = self.pin(&id).filter(|pin| pin.kind == "group") else {
            return;
        };
        let held = hands::held().shift;
        if self.desk.closed.as_ref() == Some(&id) || (Style::of(&pin).on("openAll") && !held) {
            return;
        }
        if let Some(press) = &mut self.press {
            press.slides = true;
        }
        self.open_flyout(&id, self.beside_tile(Some(at)), false);
        // What opens may take the hand.
        self.hands.hold();
    }

    /// Let go: on one of the list it opens it; where it began the list stays;
    /// anywhere else it was thought better of.
    pub(super) fn end_slide(&mut self) {
        let one = self.desk.fly.as_mut().and_then(super::panel::Panel::under);
        if let Some(act) = one {
            self.use_in_flyout(act, hands::held());
        } else if self.over.is_none() || self.touched().is_none() {
            let on = self
                .desk
                .fly
                .as_ref()
                .is_some_and(super::panel::Panel::over_it);
            if !on {
                self.close_flyout();
            }
        }
        self.see_busy();
        self.wake();
    }

    /// The widget whose end the pointer is on, to pull it, and how many icons
    /// long it is. What it reads decides how long the one of the system is.
    pub(super) fn at_end(&self) -> Option<(usize, u8)> {
        const REACH: f32 = 7.0;
        if self.vertical() {
            return None;
        }
        let at = self.over?;
        let shown = self.shown.get(at)?;
        let pin = self.cfg.pinned.iter().find(|pin| pin.id == shown.tile.id)?;
        let sized = pin.kind == "widget" && cards::widget_of(pin) != "system";
        // Of one that is not whole its end is not seen.
        if !sized || shown.part < 1.0 || !matches!(shown.tile.face, Face::Card(_)) {
            return None;
        }
        let [along, across] = self.along(self.on_bar()?);
        let end = shown.place.at + shown.place.length;
        let inside = (self.layout.pad[1]..self.layout.pad[1] + self.layout.size).contains(&across);
        ((end - REACH..=end + 1.0).contains(&along) && inside).then(|| (at, cards::cells(pin)))
    }

    /// Its end is told apart, and the pointer says that it can be pulled.
    pub(super) fn see_end(&mut self) {
        let pulls = self
            .press
            .as_ref()
            .is_some_and(|press| press.sizes.is_some());
        let now = match &self.press {
            Some(press) if pulls => press.id.clone(),
            Some(_) => None,
            None => self.at_end().map(|(at, _)| self.shown[at].tile.id.clone()),
        };
        hands::sizes(now.is_some());
        if now != self.end {
            let was = std::mem::replace(&mut self.end, now);
            for id in [was, self.end.clone()].into_iter().flatten() {
                self.repaint(&id);
            }
        }
    }

    pub(super) fn pointer_left(&mut self) {
        if std::mem::replace(&mut self.near, false) {
            self.comings.pointer(false, Instant::now());
            self.wake();
        }
        self.see_end();
        self.reach();
    }

    /// Nobody said that it was let go, and it was.
    pub(super) fn press_ends(&mut self) {
        const LATE: Duration = Duration::from_millis(200);
        let ended = |press: &Press| {
            let still = press.drag.is_none() && !press.edge;
            still && press.left.is_some_and(|since| since.elapsed() > LATE)
        };
        if self.press.as_ref().is_some_and(ended) {
            if !hands::pressed() {
                self.press = None;
                self.see_busy();
                self.pointer_left();
            } else if let Some(press) = &mut self.press {
                press.left = None;
            }
        }
    }

    /// The tile the pointer is right on. `over` is more generous: there a
    /// click goes to the nearest one.
    fn touched(&self) -> Option<usize> {
        self.touched_by(0.0)
    }

    /// The same, this many units short of it or past it along the bar.
    fn touched_by(&self, short: f32) -> Option<usize> {
        let at = self.over?;
        let shown = self.shown.get(at)?;
        let [along, across] = self.along(self.on_bar()?);
        let far = matches!(self.cfg.edge.as_str(), "top" | "left");
        let off = if far {
            across
        } else {
            self.layout.depth - across
        };
        let pose = self.wave.poses().nth(at);
        let drawn = Drawn {
            place: shown.place,
            whole: matches!(shown.tile.face, Face::Card(_) | Face::Wide { .. }),
            scale: pose.map_or(1.0, |pose| pose.scale),
            push: pose.map_or(0.0, |pose| pose.push),
        };
        [0.0, short, -short]
            .into_iter()
            .any(|by| self.layout.touches(drawn, [along + by, off]))
            .then_some(at)
    }

    fn down(&mut self) {
        // The bar takes the keyboard from nobody: a menu does not hear of it.
        let flyout = self.desk.flyout.as_ref();
        let flyout = flyout.map(|flyout| flyout.root().to_string());
        let gauge = self.desk.gauge.as_ref().map(|gauge| gauge.id.clone());
        self.desk.closed = flyout.or(gauge);
        let open = self.desk.open();
        // With the gallery open, a widget is pressed to change it.
        let picks = self.gallery_open() && self.over_widget();
        if picks {
            self.close_others();
        } else {
            self.close_panels();
            if open {
                self.hands.hold();
            }
        }
        let Some(from) = self.on_bar() else { return };
        self.hint.hide();
        self.hint_at = None;
        let id = self
            .over
            .and_then(|at| self.shown.get(at))
            .map(|shown| shown.tile.id.clone());
        let sizes = self.at_end().zip(pointer_at());
        let sizes = sizes.map(|((_, was), [from, _])| Sizes {
            was,
            from,
            moved: false,
        });
        self.press = Some(Press {
            id,
            from,
            since: Instant::now(),
            drag: None,
            edge: false,
            beside: self.touched_by(NEAR).is_none(),
            sizes,
            slides: false,
            left: None,
        });
        self.slide_begins();
        self.see_busy();
        self.wake();
        if let Some(at) = self.over {
            self.paint_tile(at);
        }
    }

    fn over_widget(&self) -> bool {
        let shown = self.over.and_then(|at| self.shown.get(at));
        shown.is_some_and(|shown| matches!(shown.tile.face, Face::Card(_)))
    }

    pub(super) fn pressed(&self, at: usize) -> bool {
        self.press
            .as_ref()
            .is_some_and(|press| press.id.as_deref() == Some(self.shown[at].tile.id.as_str()))
            && self.over == Some(at)
    }

    fn up(&mut self, held: Held) {
        // It is let go where it is let go: on a busy PC all of a gesture comes
        // at once, and what was between is not seen.
        let far = |[x, y]: [f32; 2], press: &Press| {
            (x - press.from[0]).hypot(y - press.from[1]) >= 6.0 && !press.edge && !press.beside
        };
        let at = self.on_bar();
        if at
            .zip(self.press.as_ref())
            .is_some_and(|(at, press)| far(at, press))
        {
            self.hold();
        }
        let Some(press) = self.press.take() else {
            return;
        };
        if press.edge {
            self.put_bar(false);
            self.reach();
            return;
        }
        if press.sizes.is_some_and(|sizes| sizes.moved) {
            // It was pulled, and not pressed.
            self.see_busy();
            self.see_end();
            return self.wake();
        }
        if press.slides && press.drag.is_none() {
            return self.end_slide();
        }
        match press.drag {
            Some(drag) => self.drop_tile(press.id.unwrap_or_default(), drag),
            None => {
                let same = self.over.filter(|&at| {
                    self.shown
                        .get(at)
                        .is_some_and(|shown| Some(&shown.tile.id) == press.id.as_ref())
                });
                if let Some(at) = same {
                    self.act(at, held);
                }
            }
        }
        self.see_busy();
        if let Some(at) = self.over {
            self.paint_tile(at);
        }
        self.wake();
    }

    // ───────────────────────────── The clicks ─────────────────────────────

    /// The button of a player, or of an app that is a card, under the pointer.
    fn button(&self, at: usize) -> Option<&'static str> {
        let shown = self.shown.get(at)?;
        let [along, across] = self.along(self.on_bar()?);
        if self.vertical() {
            return None;
        }
        let place = [
            shown.place.at + shown.slides,
            self.layout.pad[1],
            shown.place.length,
            self.layout.size,
        ];
        let buttons = match &shown.tile.face {
            Face::Card(card) => match &card.body {
                cards::Body::Player { .. } => {
                    // Only its cover: who comes and clicks at once opens it.
                    let small = place[2] < self.layout.size * 1.5;
                    if small && self.over_since.elapsed() < SEEN {
                        return None;
                    }
                    super::songs::buttons(place, self.layout.size, true)
                }
                _ => return self.push(card, [along - place[0], across - place[1]]),
            },
            Face::Wide { actions, .. } => draw::wide_buttons(place, self.layout.size, actions),
            _ => return None,
        };
        let hit = |&(_, [x, y, w, h]): &(&'static str, [f32; 4])| {
            along >= x && along < x + w && across >= y && across < y + h
        };
        buttons.into_iter().find(hit).map(|(what, _)| what)
    }

    /// The one of a card under the pointer. They came with it: one that comes
    /// and clicks at once did not see them, and opens the card.
    fn push(&self, card: &cards::Card, [x, y]: [f32; 2]) -> Option<&'static str> {
        if card.form == "go" {
            // It does not come: it is always there.
            let wide = self.over.and_then(|at| self.shown.get(at))?.place.length;
            let on = |[left, top, w, h]: [f32; 4]| {
                (left..left + w).contains(&x) && (top..top + h).contains(&y)
            };
            if on(cards::go_button(wide, self.layout.size)) {
                return Some("chore");
            }
            let five = cards::go_five(wide, self.layout.size);
            return five.is_some_and(on).then_some("five");
        }
        if self.over_since.elapsed() < SEEN {
            return None;
        }
        let wide = self.over.and_then(|at| self.shown.get(at))?.place.length;
        let all = cards::pushes(card.buttons, wide, self.layout.size);
        let hit = |(_, [left, top, w, h]): &(cards::Push, [f32; 4])| {
            (*left..left + w).contains(&x) && (*top..top + h).contains(&y)
        };
        let (push, _) = all.into_iter().find(hit)?;
        Some(match push {
            cards::Push::Begin | cards::Push::Wait => "chore",
            cards::Push::Five => "five",
            cards::Push::Softer => "softer",
            cards::Push::Mute => "mute",
            cards::Push::Louder => "louder",
        })
    }

    fn act(&mut self, at: usize, held: Held) {
        let Some(tile) = self.shown.get(at).map(|shown| shown.tile.clone()) else {
            return;
        };
        self.hint.hide();
        if let Some(action) = tile
            .id
            .strip_prefix(":pulso:")
            .filter(|_| matches!(tile.face, Face::Action { .. }) && self.pin(&tile.id).is_none())
        {
            match action {
                "MOVE" if super::studio::panel() => self.move_monitor(),
                "PREPARE" if self.cfg.media_tools.pulso => {
                    let anchor = self.beside_tile(Some(at));
                    self.open_menu(Menu::Pulso, anchor, false);
                }
                "EDITOR" if self.cfg.media_tools.estudio => self.open_prefs(Some("estudio")),
                "SWAP" | "CUT" | "PAUSE" | "RESUME" | "STOP" => {
                    super::studio::dispatch(action, self.cfg.media_tools.clone())
                }
                _ => {}
            }
            return;
        }
        if self.picks_for_gallery(at, held) {
            return;
        }
        if let Face::Welcome = tile.face {
            return self.open_prefs(Some("apps:add"));
        }
        if let Face::Guess(..) = tile.face {
            if let Some(guess) = self.around.guess.clone() {
                let pin = PinnedApp {
                    path: guess.path,
                    name: guess.name,
                    kind: "app".into(),
                    ..Default::default()
                };
                self.launch(pin, None);
            }
            return;
        }
        if let Some(button) = self.button(at) {
            return self.press_button(&tile.id, button);
        }
        let Some(pin) = self.pin(&tile.id) else {
            return;
        };
        match pin.kind.as_str() {
            "separator" => {}
            "trash" => {
                let bin = PinnedApp {
                    path: "shell:RecycleBinFolder".into(),
                    ..pin
                };
                self.launch(bin, None);
            }
            "action" if pin.action.as_deref() == Some("dictate") => {
                self.dictate();
            }
            "action" => {
                super::open_prefs(None);
            }
            "group" if Style::of(&pin).on("openAll") && !held.shift => self.open_all(&pin),
            "folder" | "group" => {
                // Pressing it again closes it.
                if self.desk.closed.take().as_ref() != Some(&pin.id) {
                    let anchor = self.beside_tile(Some(at));
                    let keyboard = self.focus.is_some();
                    self.open_flyout(&pin.id, anchor, keyboard);
                }
            }
            "widget" if cards::widget_of(&pin) == "pulso" => {
                let opts = &self.cfg.media_tools;
                if crate::pulse::AVAILABLE {
                    if !crate::pulse::show_panel()
                        && !crate::pulse::preview(opts.clone(), || tell(Tell::Studio))
                    {
                        self.open_prefs(Some(if opts.pulse { "pulso" } else { "plugins" }));
                    }
                } else if opts.pulso || opts.estudio || super::studio::state().active() {
                    super::studio::dispatch("SWAP", opts.clone());
                } else {
                    self.open_prefs(Some("plugins"))
                }
            }
            "widget" => {
                if self.desk.closed.take().as_ref() == Some(&pin.id) {
                    return;
                }
                let anchor = self.beside_tile(Some(at));
                let keyboard = self.focus.is_some();
                self.open_gauge(&pin.id, anchor, keyboard);
            }
            _ => self.open_app(pin, held),
        }
    }

    fn open_app(&mut self, pin: PinnedApp, held: Held) {
        let windows: Vec<Window> = self.around.open.of(&pin).into_iter().cloned().collect();
        let waiting: Vec<i64> = windows
            .iter()
            .map(|window| window.hwnd)
            .filter(|window| self.around.attention.contains(window))
            .map(|window| window as i64)
            .collect();
        // The one that calls is the one that is wanted.
        let calls = (waiting.len() == 1).then(|| waiting[0] as isize);
        if !waiting.is_empty() {
            crate::windows_commands::dismiss_attention(waiting);
        }
        if held.shift && held.ctrl {
            return self.launch(pin, Some("runas"));
        }
        if held.shift || !self.cfg.focus_if_running || windows.is_empty() {
            return self.launch(pin, None);
        }
        if let Some(window) = calls.filter(|_| windows.len() > 1) {
            self.comings.done(Instant::now());
            win::focus_window(window);
            return;
        }
        // Several: the person says which. A tucked bar has nowhere to ask.
        if windows.len() > 1 && self.out {
            let at = self.shown.iter().position(|shown| shown.tile.id == pin.id);
            let anchor = self.beside_tile(at);
            let keyboard = self.focus.is_some();
            return self.open_menu(Menu::Windows(pin.id), anchor, keyboard);
        }
        self.comings.done(Instant::now());
        win::toggle_window(windows[0].hwnd);
    }

    pub(super) fn launch(&mut self, pin: PinnedApp, verb: Option<&'static str>) {
        self.comings.done(Instant::now());
        self.starting = Some((pin.id.clone(), Instant::now() + STARTS));
        self.repaint(&pin.id);
        start(pin, verb);
    }

    /// Everything a group holds. What is open only comes forward, and first,
    /// so the new windows end on top.
    pub(super) fn open_all(&mut self, group: &PinnedApp) {
        self.comings.done(Instant::now());
        self.starting = Some((group.id.clone(), Instant::now() + STARTS));
        self.repaint(&group.id);
        let mut all: Vec<(PinnedApp, Option<isize>)> = group
            .children
            .iter()
            .filter(|pin| matches!(pin.kind.as_str(), "app" | "folder") && !pin.path.is_empty())
            .map(|pin| {
                let open = self.around.open.of(pin).first().map(|window| window.hwnd);
                let open = open.filter(|_| pin.kind == "app" && self.cfg.focus_if_running);
                (pin.clone(), open)
            })
            .collect();
        all.sort_by_key(|(_, open)| open.is_none());
        std::thread::spawn(move || {
            for (pin, open) in all {
                match open {
                    Some(window) => {
                        win::focus_window(window);
                    }
                    None => start(pin, None),
                }
                // A dozen programs at once stall a slow disk.
                std::thread::sleep(Duration::from_millis(180));
            }
        });
    }

    pub(super) fn press_button(&mut self, id: &str, button: &'static str) {
        match button {
            "toggle" => {
                if let Some(media) = &mut self.around.readings.media {
                    media.playing = !media.playing;
                }
                self.refresh();
                spawn(crate::media::media_toggle());
            }
            "next" => {
                spawn(crate::media::media_next());
            }
            "prev" => {
                spawn(crate::media::media_prev());
            }
            "chore" | "five" => {
                use super::chores::{self, Chore, Writing};
                let chore = match button {
                    "five" => Chore::More,
                    _ => Chore::Toggle,
                };
                let now = self.said_at;
                self.change(|pins| {
                    if let Some(pin) = super::pins::find_mut(pins, id) {
                        let style = pin.style.get_or_insert_with(|| json!({}));
                        chores::apply(&chore, style, "", &Writing::New, (&now, String::new()));
                    }
                });
            }
            "softer" | "mute" | "louder" => {
                let Some((level, muted)) = self.around.readings.volume else {
                    return;
                };
                let (level, muted) = match button {
                    "mute" => (level, !muted),
                    "softer" => ((level - 5.0).max(0.0).round(), false),
                    _ => ((level + 5.0).min(100.0).round(), false),
                };
                self.around.readings.volume = Some((level, muted));
                self.refresh();
                spawn(crate::media::volume_set_state(level as u32, muted));
            }
            // What a browser or a calendar offers as a card.
            _ => {
                if let Some(mut pin) = self.pin(id) {
                    if button == "lock" {
                        pin.args.extend(private_window(&pin).map(Into::into));
                    }
                    self.launch(pin, None);
                }
            }
        }
    }

    fn middle(&mut self, held: Held) {
        let pin = self
            .over
            .and_then(|at| self.shown.get(at))
            .and_then(|shown| self.pin(&shown.tile.id));
        let Some(pin) = pin.filter(|pin| !pin.path.is_empty() && self.cfg.takes("middle")) else {
            return;
        };
        if !matches!(pin.kind.as_str(), "app" | "folder") {
            return;
        }
        if held.ctrl {
            spawn(crate::files::open_location(pin.path));
        } else {
            self.launch(pin, None);
        }
    }

    pub(super) fn menu(&mut self, at: Option<usize>, keys: bool) {
        let tile = at
            .and_then(|at| self.shown.get(at))
            .map(|shown| &shown.tile);
        let which = match tile {
            Some(tile) if matches!(tile.face, Face::Guess(..)) => Menu::Guess,
            Some(tile) if !tile.id.is_empty() => Menu::Pin(tile.id.clone()),
            _ => Menu::Dock,
        };
        self.close_panels();
        let on = at.filter(|_| which != Menu::Dock);
        let anchor = self.beside_tile(on);
        self.open_menu(which, anchor, keys);
    }

    fn wheel(&mut self, turned: f32, held: Held) {
        if self.layout.beyond() > 0.0 && !held.alt {
            self.scroll_to(self.scroll_wanted + turned * 120.0);
            return;
        }
        let pin = self
            .over
            .and_then(|at| self.shown.get(at))
            .and_then(|shown| self.pin(&shown.tile.id));
        let Some(pin) = pin.filter(|pin| pin.kind == "widget") else {
            return;
        };
        let style = Style::of(&pin);
        let widget = cards::widget_of(&pin);
        let turns = widget == "volume" && self.cfg.takes("wheelVolume");
        if turns || (widget == "media" && style.on("scrollVolume")) {
            let Some((level, _)) = self.around.readings.volume else {
                return;
            };
            let step = pin
                .style
                .as_ref()
                .and_then(|style| style["volumeStep"].as_f64())
                .unwrap_or(3.0)
                .clamp(1.0, 10.0) as f32;
            let level = (level - turned.signum() * step).clamp(0.0, 100.0).round();
            self.around.readings.volume = Some((level, level <= 0.0));
            self.refresh();
            spawn(crate::media::volume_set(level as u32));
        } else if held.ctrl && self.cfg.takes("wheelLook") {
            const VARIANTS: [&str; 3] = ["glass", "solid", "minimal"];
            let now = Style::of(&pin).text("variant").to_string();
            let now = VARIANTS.iter().position(|one| *one == now).unwrap_or(0) as f32;
            let next = VARIANTS[(now + turned.signum()).rem_euclid(3.0) as usize];
            self.change(|pins| super::pins::style(pins, &pin.id, "variant", json!(next)));
        }
    }

    pub(super) fn scroll_to(&mut self, wanted: f32) {
        self.scroll_wanted = wanted.clamp(0.0, self.layout.beyond());
        self.wake();
    }

    // ─────────────────────────── The keyboard ───────────────────────────

    fn focus_on(&mut self, at: usize) {
        let was = self.focus.replace(at);
        self.keyed = at;
        for at in [was, Some(at)].into_iter().flatten() {
            self.paint_tile(at);
        }
        let Some(shown) = self.shown.get(at) else {
            return;
        };
        let place = shown.place;
        // One that is out of sight is brought into it.
        let (from, to) = (self.scroll, self.scroll + self.layout.shown);
        if place.at < from + ROOM {
            self.scroll_to(place.at - AROUND);
        } else if place.at + place.length > to - ROOM {
            self.scroll_to(place.at + place.length + AROUND - self.layout.shown);
        }
        self.describe();
        let (name, detail) = self.hint_of(at);
        self.show_hint(at, &name, &detail);
    }

    /// For who cannot see it.
    pub(super) fn describe(&self) {
        use super::aloud::{tell, Item, Scene, Whole};
        use super::sheet::Role;
        let [x, y, w, h] = self.bar;
        let items = self.shown.iter().map(|shown| {
            let from = (shown.place.at - self.scroll) * self.scale;
            let long = shown.place.length * self.scale;
            let line = matches!(shown.tile.face, Face::Line);
            Item {
                name: shown.tile.name.clone(),
                detail: shown.tile.detail.clone(),
                role: if line { Role::None } else { Role::Button },
                at: if self.vertical() {
                    [x, y + from, w, long]
                } else {
                    [x + from, y, long, h]
                },
                acts: !line,
                ..Default::default()
            }
        });
        let scene = Scene {
            name: "Booki".into(),
            whole: Whole::Bar,
            at: self.bar,
            items: items.collect(),
            focus: self.focus,
        };
        tell(self.hands.window, scene);
    }

    fn key(&mut self, key: u16, held: Held) {
        self.comings.busy(true, Instant::now());
        let stops: Vec<usize> = (0..self.shown.len())
            .filter(|&at| !matches!(self.shown[at].tile.face, Face::Line))
            .collect();
        let Some(&last) = stops.last() else { return };
        let here = self.focus.unwrap_or(0);
        let before = || stops.iter().rev().find(|&&at| at < here).copied();
        let after = || stops.iter().find(|&&at| at > here).copied();
        let is = |code: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| key == code.0;
        if is(VK_LEFT) || is(VK_UP) {
            self.focus_on(before().unwrap_or(here));
        } else if is(VK_RIGHT) || is(VK_DOWN) {
            self.focus_on(after().unwrap_or(here));
        } else if is(VK_HOME) {
            self.focus_on(stops[0]);
        } else if is(VK_END) {
            self.focus_on(last);
        } else if is(VK_RETURN) || is(VK_SPACE) {
            self.act(here, held);
        } else if is(VK_APPS) || (is(VK_F10) && held.shift) {
            self.menu(Some(here), true);
        } else if is(VK_ESCAPE) {
            self.hint.hide();
            let now = Instant::now();
            self.comings.busy(false, now);
            self.comings.done(now);
        }
    }

    // ───────────────────────────── The names ─────────────────────────────

    fn hint_of(&self, at: usize) -> (String, String) {
        let tile = &self.shown[at].tile;
        let mut detail = match &tile.face {
            Face::Card(_) | Face::Guess(..) => tile.detail.clone(),
            Face::Action { .. } if tile.id.starts_with(":pulso:") => tile.detail.clone(),
            Face::Action { lit: true, .. } => tile.detail.clone(),
            _ if tile.waiting => tile.detail.clone(),
            _ => String::new(),
        };
        if let Some(pin) = self.pin(&tile.id).filter(|pin| pin.kind == "app") {
            let count = self.around.open.of(&pin).len();
            if count > 1 && self.cfg.focus_if_running {
                let words = words(native_text::current());
                detail = words.with("hint.pickWindow", "n", &count.to_string());
            }
        }
        // What the card already shows whole is not said again.
        let detail = detail
            .strip_prefix(&format!("{} · ", tile.name))
            .unwrap_or(&detail);
        let detail = if *detail == *tile.name { "" } else { detail };
        (tile.name.clone(), detail.to_string())
    }

    pub(super) fn show_hint(&mut self, at: usize, name: &str, detail: &str) {
        let (Some(shown), Some(skin)) = (self.shown.get(at), &self.skin) else {
            return;
        };
        let grown = self.wave.poses().nth(at).map_or(1.0, |pose| pose.scale);
        let out = 10.0 + (grown - 1.0) * self.layout.size;
        let middle = shown.place.at + shown.place.length / 2.0 - self.scroll;
        let depth = self.layout.depth;
        let from = match self.cfg.edge.as_str() {
            "top" => [middle, depth + out],
            "left" => [depth + out, middle],
            "right" => [-out, middle],
            _ => [middle, -out],
        };
        let beside = [
            self.bar[0] + from[0] * self.scale,
            self.bar[1] + from[1] * self.scale,
        ];
        let shown = self.hint.show(
            &self.paint,
            skin,
            self.scale,
            [name, detail],
            None,
            beside,
            &self.cfg.edge,
            self.area,
        );
        if let Err(error) = shown {
            log::debug!("bar: {error}");
        }
    }

    /// What is in the hand or happens to it, by the pointer.
    pub(super) fn show_name_at_pointer(&mut self, name: &str, picture: Option<&Pixels>) {
        let (Some([x, y]), Some(skin)) = (pointer_at(), &self.skin) else {
            return;
        };
        let at = [x as f32, y as f32 - 14.0 * self.scale];
        let shown = self.hint.show(
            &self.paint,
            skin,
            self.scale,
            [name, ""],
            picture,
            at,
            "bottom",
            self.area,
        );
        if let Err(error) = shown {
            log::debug!("bar: {error}");
        }
    }

    /// The pointer went to another tile.
    pub(super) fn over_changed(&mut self) {
        self.over_since = Instant::now();
        if self.press.is_some() || self.focus.is_some() {
            return;
        }
        if let Some(at) = self.over {
            self.read_ahead(&self.shown[at].tile.id);
        }
        let now = Instant::now();
        let quiet = !self.cfg.show_labels || self.desk.busy();
        let speaks = self
            .over
            .filter(|&at| !quiet && !matches!(self.shown[at].tile.face, Face::Line));
        // The first waits for a hand that rests; after it, the next one comes
        // at once.
        if self.hint.shows() {
            self.warm = now + Duration::from_millis(500);
        }
        let waits = match now < self.warm {
            true => super::motion::NEXT_NAME,
            false => super::motion::FIRST_NAME,
        };
        self.hint_at = speaks.map(|_| now + waits);
        if speaks.is_none() || now >= self.warm {
            self.hint.hide();
        }
    }

    pub(super) fn see_hint(&mut self, now: Instant) {
        if !self.hint_at.is_some_and(|at| now >= at) {
            return;
        }
        self.hint_at = None;
        if let Some(at) = self
            .over
            .filter(|_| self.press.is_none() && !self.desk.busy())
        {
            let (name, detail) = self.hint_of(at);
            self.show_hint(at, &name, &detail);
        }
    }

    pub(super) fn repaint(&self, id: &str) {
        if let Some(at) = self.shown.iter().position(|shown| shown.tile.id == id) {
            self.paint_tile(at);
        }
    }

    // ─────────────────────── From the rest of Booki ───────────────────────

    pub(super) fn called(&mut self, call: super::Call) {
        use super::Call;
        let now = Instant::now();
        match call {
            Call::Summon { keyboard } => {
                let next = self.comings.summon(now);
                self.follow(next);
                if keyboard && self.comings.out() {
                    self.hands.listen();
                }
            }
            Call::Beckon { pushed } => {
                let next = self.comings.beckon(pushed, now);
                self.follow(next);
            }
            Call::Toggle => {
                let next = self.comings.toggle(now);
                self.follow(next);
                if self.comings.out() {
                    self.hands.listen();
                }
            }
            Call::Launcher => {
                let next = self.comings.summon(now);
                self.follow(next);
                if self.comings.out() {
                    self.open_hunt();
                }
            }
            Call::NotchPreview => {
                self.notch.preview(&self.cfg.edge);
                self.wake();
            }
            Call::Pin(id) => self.open_pin(&id),
            Call::Nth(at) => {
                let pin = self
                    .cfg
                    .pinned
                    .iter()
                    .filter(|pin| pin.kind != "separator")
                    .nth(at)
                    .map(|pin| pin.id.clone());
                if let Some(id) = pin {
                    self.open_pin(&id);
                }
            }
        }
    }

    /// Opened by its shortcut, wherever it is.
    pub(super) fn open_pin(&mut self, id: &str) {
        let held = Held::default();
        let whole = self.cfg.pinned.iter().find_map(|pin| {
            if pin.id == id {
                return Some((pin.clone(), true));
            }
            let child = pin.children.iter().find(|child| child.id == id)?;
            Some((child.clone(), false))
        });
        let Some((pin, on_bar)) = whole else { return };
        let panel = matches!(pin.kind.as_str(), "group" | "folder" | "widget");
        if panel {
            let next = self.comings.summon(Instant::now());
            self.follow(next);
            let holder = super::pins::group_of(&self.cfg.pinned, id).map(|group| group.id.as_str());
            let on = holder.unwrap_or(id);
            let at = self.shown.iter().position(|shown| shown.tile.id == on);
            let anchor = self.beside_tile(at);
            if pin.kind == "widget" {
                self.open_gauge(id, anchor, false);
                return;
            }
            return self.open_flyout(id, anchor, false);
        }
        match self.shown.iter().position(|shown| shown.tile.id == id) {
            Some(at) if on_bar => self.act(at, held),
            _ if pin.action.as_deref() == Some("dictate") => self.dictate(),
            _ if pin.kind == "action" => self.open_prefs(None),
            _ => self.open_app(pin, held),
        }
    }
}

/// How each browser opens a window that keeps nothing.
fn private_window(pin: &PinnedApp) -> Option<&'static str> {
    const FLAGS: [(&[&str], &str); 4] = [
        (&["msedge"], "--inprivate"),
        (
            &["firefox", "librewolf", "waterfox", "floorp", "zen"],
            "--private-window",
        ),
        (&["opera"], "--private"),
        (&["chrome", "brave", "vivaldi"], "--incognito"),
    ];
    let said = format!("{} {}", pin.path, pin.name).to_lowercase();
    FLAGS
        .iter()
        .find(|(names, _)| names.iter().any(|name| said.contains(name)))
        .map(|(_, flag)| *flag)
}

/// Start a program off the bar's thread; the bar says it when it fails.
fn start(pin: PinnedApp, verb: Option<&'static str>) {
    std::thread::spawn(move || {
        let args = Some(pin.args.clone());
        let asked = crate::launch::launch_app(pin.path, args, verb.map(Into::into));
        if let Err(error) = block_on(asked) {
            log::warn!("launch: {error}");
            tell(Tell::Failed(pin.id, pin.name));
        }
    });
}

/// Whether its program was started and has no window yet.
pub(super) fn starting(stage: &Stage, shown: &Shown) -> bool {
    shown.tile.running == 0
        && stage
            .starting
            .as_ref()
            .is_some_and(|(id, _)| *id == shown.tile.id && !id.is_empty())
}
