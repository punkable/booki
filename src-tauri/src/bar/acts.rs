//! What the bar does when it is used. Programs, music and volume are done
//! here; the panel of a widget is asked of the dock's page, which is only on
//! the screen meanwhile.
use super::cards::{self, Style};
use super::comings::{Habit, Move};
use super::draw::{self, ROOM};
use super::hands::{self, Hand, Held};
use super::notes::{Button, Note};
use super::reorder::{aim, Aim, Other};
use super::screen::{Shown, Stage, AROUND};
use super::sheet::{Act, Menu};
use super::tiles::{Face, Window};
use super::words::words;
use super::{rearrange, tell, Tell};
use crate::config::{self, PinnedApp};
use crate::{dock_window, native_text, win, FULLSCREEN_BLACKOUT};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::async_runtime::{block_on, spawn};
use tauri::{Emitter, Manager};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_APPS, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Going into the edge takes this long.
const LEAVES: Duration = Duration::from_millis(183);
/// The page has this long to open what it was asked for.
pub(super) const ANSWERS: Duration = Duration::from_millis(1800);
/// A newer Booki is looked for this often; the first page does it at once.
pub(super) const UPDATES: Duration = Duration::from_secs(4 * 3600);
const LONG_PRESS: Duration = Duration::from_millis(550);
/// Holding one tile over another makes a group after this.
const GROUPS: Duration = Duration::from_millis(160);
const STARTS: Duration = Duration::from_secs(4);

/// The main button went down on something.
pub(super) struct Press {
    /// The tile, or None on the bar itself.
    id: Option<String>,
    from: [f32; 2],
    since: Instant,
    pub drag: Option<Drag>,
    /// The bar itself is on its way to another edge.
    pub edge: bool,
}

/// A tile that is being moved.
pub(super) struct Drag {
    /// Where it was taken, from its corner.
    pub grab: [f32; 2],
    pub at: [f32; 2],
    armed: Option<(String, Instant)>,
    groups: bool,
    /// Letting go takes it off.
    leaves: bool,
    /// It is too far for letting go to do anything.
    away: bool,
}

/// Where the pointer is on the screen.
pub(super) fn pointer_at() -> Option<[i32; 2]> {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at).ok()? };
    Some([at.x, at.y])
}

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
    fn along(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        if self.vertical() {
            [y + self.scroll, x]
        } else {
            [x + self.scroll, y]
        }
    }

    // ───────────────────────── Coming and going ─────────────────────────

    pub(super) fn follow(&mut self, next: Option<Move>) {
        self.follow_desk(next);
        match next {
            None => {}
            Some(Move::ComeOut) => self.come_out(),
            Some(Move::Tuck) => self.tuck(),
            Some(Move::Vanish) => {
                FULLSCREEN_BLACKOUT.store(true, Ordering::Relaxed);
                self.leave_now();
                self.hide_notch();
                self.say_out();
            }
            Some(Move::Return { out }) => {
                FULLSCREEN_BLACKOUT.store(false, Ordering::Relaxed);
                self.low = false;
                if out {
                    self.come_out();
                } else {
                    self.show_notch();
                    self.say_out();
                }
            }
        }
    }

    fn say_out(&self) {
        let _ = self.app.emit("booki://bar-out", self.comings.out());
    }

    fn hide_notch(&mut self) {
        self.close_card();
        self.notch.stand(&self.app, false, &self.cfg.edge);
        if let Some(page) = self.app.get_webview_window("notch") {
            let _ = page.hide();
        }
        crate::resting::changed();
    }

    fn show_notch(&mut self) {
        if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
            self.notch.stand(&self.app, true, &self.cfg.edge);
            self.wake();
        }
    }

    pub(super) fn notch_hands(&mut self) {
        use super::notch::Wish;
        let delay = Duration::from_millis(u64::from(self.cfg.reveal_delay));
        let mut wishes = self.notch.hear(&self.app, delay);
        wishes.extend(self.notch.due(&self.app, Instant::now()));
        for wish in wishes {
            let now = Instant::now();
            match wish {
                Wish::Dock => {
                    let next = self.comings.summon(now);
                    self.follow(next);
                }
                Wish::Beckon => {
                    let next = self.comings.beckon(false, now);
                    self.follow(next);
                }
                Wish::Menu => {
                    let next = self.comings.summon(now);
                    self.follow(next);
                    self.menu(None, false);
                }
                Wish::Card => self.open_card(true),
                Wish::Files(over) => self.files_on_notch(over),
                Wish::Edge(edge) => dock_window::set_dock_edge(self.app.clone(), edge.into()),
            }
        }
        if self.notch.waits_to_be_painted() {
            self.wake();
        }
    }

    /// One frame of the notch. True when it rests.
    pub(super) fn step_notch(&mut self, dt: f32) -> bool {
        let Some(skin) = &self.skin else { return true };
        let media = self.around.readings.media.as_ref();
        let cover = super::screen::cover_of(media);
        if let Some(cover) = cover.as_ref().filter(|_| self.notch.shows()) {
            self.pictures.want(cover);
        }
        let cover = cover.and_then(|cover| self.pictures.get(&cover));
        let calm = !self.world.animations;
        self.notch.step(&self.paint, skin, cover, dt, calm)
    }

    pub(super) fn come_out(&mut self) {
        self.leaves_at = None;
        self.out = true;
        super::OUT.store(true, Ordering::Release);
        self.refresh();
        self.settle_window();
        self.slide(true);
        self.hide_notch();
        self.move_note();
        self.say_out();
        // The pointer may already be where it comes out.
        self.wake();
    }

    fn tuck(&mut self) {
        self.hint.hide();
        self.hands.hide();
        self.slide(false);
        self.leaves_at = Some(Instant::now() + LEAVES);
        self.over = None;
        self.near = false;
        self.guest_until = None;
        self.say_out();
    }

    fn leave_now(&mut self) {
        self.leaves_at = None;
        self.out = false;
        self.follow_readings();
        super::OUT.store(false, Ordering::Release);
        self.near = false;
        self.hint.hide();
        self.settle_window();
        self.see_guest();
    }

    /// What was due by now. False when nothing was.
    pub(super) fn due(&mut self) {
        let now = Instant::now();
        if self.leaves_at.is_some_and(|at| now >= at) {
            self.leave_now();
            self.show_notch();
            self.move_note();
        }
        if self.guest_until.is_some_and(|until| now >= until) {
            // One that is still being made has its time counted from then.
            self.guest_until = (!crate::page::ready("dock") && self.guest).then(|| now + ANSWERS);
            self.see_guest();
        }
        if crate::page::next_tidy().is_some_and(|at| now >= at) {
            crate::page::tidy(&self.app);
        }
        if now >= self.updates_at {
            self.updates_at = now + UPDATES;
            let look = json!({ "do": "updates" });
            crate::page::tell(&self.app, "dock", "booki://bar-act", look);
        }
        if self.prepare_at.take_if(|at| now >= *at).is_some() {
            crate::page::prepare(&self.app, "dock");
        }
        if let Some((id, _)) = self.starting.take_if(|(_, at)| now >= *at) {
            self.repaint(&id);
        }
        let next = self.comings.due(now);
        self.follow(next);
        self.due_notes(now);
        self.due_gauge(now);
        self.tell_name(now);
        self.see_hint(now);
    }

    pub(super) fn next_due(&self) -> Option<Instant> {
        [
            self.leaves_at,
            self.guest_until,
            self.starting.as_ref().map(|(_, at)| *at),
            self.hint_at,
            self.prepare_at,
            Some(self.updates_at),
            crate::page::next_tidy(),
            self.notch.next(),
            self.desk.next(),
            self.gauge_due(),
            self.comings.next(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(super) fn follow_settings(&mut self) {
        let now = Instant::now();
        let habit = Habit::of(&self.cfg);
        let next = if std::mem::replace(&mut self.begun, true) {
            self.comings.follow(habit, now)
        } else {
            self.comings.scene = *crate::watch::screen::SCENE
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            self.comings.begin(habit, now)
        };
        self.follow(next);
        self.look_for_focus();
    }

    /// A focus block that asks for a quiet screen.
    pub(super) fn look_for_focus(&mut self) {
        fn any(pins: &[PinnedApp], now: f64) -> bool {
            pins.iter().any(|pin| {
                let ask = pin.widget.as_deref() == Some("focus")
                    && pin.style.as_ref().is_some_and(|style| {
                        style["endsAt"].as_f64().is_some_and(|end| end > now)
                            && style["tuckDuringFocus"] == true
                    });
                ask || any(&pin.children, now)
            })
        }
        let quiet = any(&self.cfg.pinned, crate::clock::now_ms() as f64);
        let next = self.comings.quiet(quiet, Instant::now());
        self.follow(next);
    }

    /// A game has the screen and the battery is ending: that is worth saying.
    pub(super) fn look_at_battery(&mut self) {
        let level = self.around.readings.battery.flatten();
        let low = level.is_some_and(|(level, charging)| level <= 10.0 && !charging);
        let was = std::mem::replace(&mut self.low, low && self.comings.scene.fullscreen);
        let wanted = self.cfg.notch_live.get("criticalPower") != Some(&Value::Bool(false));
        if !low || was || !wanted || !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
            return;
        }
        let level = level.map_or(0.0, |(level, _)| level);
        let text = words(native_text::current()).get("notch.batteryLow");
        let mut note = Note::news("battery", text, Vec::new()).says(format!("{level:.0}%"));
        note.urgent = true;
        self.say(note);
    }

    // ───────────────────────────── The page ─────────────────────────────

    /// Have the page open something beside the bar.
    pub(super) fn ask(&mut self, what: &str, mut more: Value) {
        self.hint.hide();
        self.guest_until = Some(Instant::now() + ANSWERS);
        self.comings.busy(true, Instant::now());
        self.see_guest();
        if let Some(page) = self.app.get_webview_window("dock") {
            if let Some([x, y]) = self.on_page() {
                more["x"] = json!(x);
                more["y"] = json!(y);
            }
            if what != "failed" && what != "drag" {
                let _ = page.set_focus();
            }
        }
        more["do"] = json!(what);
        more["scroll"] = json!(self.scroll);
        crate::page::tell(&self.app, "dock", "booki://bar-act", more);
    }

    fn tell_edge(&self, what: &str, cancel: bool) {
        // Where the hand is now is all that counts: nothing waits for a page
        // that is still coming, but the end does.
        if what == "edgeAt" && !crate::page::ready("dock") {
            return;
        }
        let [x, y] = self.on_page().unwrap_or_default();
        let told = json!({ "do": what, "x": x, "y": y, "cancel": cancel, "scroll": self.scroll });
        crate::page::tell(&self.app, "dock", "booki://bar-act", told);
    }

    /// The pointer as the page counts.
    fn on_page(&self) -> Option<[f32; 2]> {
        let page = crate::page::window("dock");
        if page == 0 {
            return None;
        }
        let window = windows::Win32::Foundation::HWND(page as *mut _);
        Some(hands::from(window, pointer_at()?).map(|side| side as f32 / self.scale))
    }

    /// The page is on the screen only while it has something to show.
    pub(super) fn see_guest(&mut self) {
        let busy = self.page.open || self.page.yields;
        let here = busy || self.guest_until.is_some();
        let busy = here || self.press.is_some() || self.dropping || self.desk.open();
        self.comings.busy(busy, Instant::now());
        let shown = (here || self.page.notice) && self.out;
        if std::mem::replace(&mut self.guest, shown) == shown {
            return;
        }
        crate::page::used("dock", shown || self.page.works);
        let Some(page) = self.app.get_webview_window("dock") else {
            return;
        };
        if shown {
            let _ = dock_window::position_dock(&page, &self.cfg.edge);
            let _ = page.set_always_on_top(self.cfg.always_on_top);
            crate::CURSOR_RESYNC.store(true, Ordering::Release);
            let _ = page.show();
            if let Ok(window) = page.hwnd() {
                win::raise_topmost(window.0 as isize);
            }
        } else {
            let _ = page.hide();
        }
        crate::resting::changed();
    }

    // ───────────────────────────── The hand ─────────────────────────────

    pub(super) fn hands(&mut self) {
        for hand in hands::done(self.hands.window) {
            let now = Instant::now();
            match hand {
                Hand::Moved => {
                    if !self.near && self.out && self.leaves_at.is_none() {
                        self.near = true;
                        self.comings.pointer(true, now);
                        self.reach();
                    }
                    self.wake();
                }
                Hand::Left => {
                    if self.press.is_none() {
                        self.pointer_left();
                    }
                }
                Hand::Down => self.down(),
                Hand::Up(held) => self.up(held),
                Hand::Twice => {
                    // The second of two clicks on a tile is a click too.
                    self.down();
                    if self.press.as_ref().is_some_and(|press| press.id.is_none()) {
                        self.press = None;
                        spawn(crate::settings_window::open_settings(self.app.clone()));
                    }
                }
                Hand::Middle(held) => self.middle(held),
                // The other button in the middle of a drag: leave it as it was.
                Hand::Menu if self.press.is_some() => {
                    if self.press.as_ref().is_some_and(|press| press.edge) {
                        self.tell_edge("edgeEnd", true);
                    }
                    self.press = None;
                    self.hands.let_go();
                    self.put_back();
                }
                Hand::Menu => self.menu(self.over, false),
                Hand::Wheel(turned, held) => self.wheel(turned, held),
                Hand::Lost => {
                    if self.press.as_ref().is_some_and(|press| press.edge) {
                        self.press = None;
                        self.tell_edge("edgeEnd", true);
                    }
                    if self.press.take().is_some_and(|press| press.drag.is_some()) {
                        self.put_back();
                    }
                    self.see_guest();
                }
                Hand::Key(key, held) => self.key(key, held),
                Hand::Keys(true) => {
                    if self.focus.is_none() {
                        self.focus_on(self.keyed.min(self.shown.len().saturating_sub(1)));
                    }
                }
                Hand::Files(_) | Hand::Letter(_) | Hand::Away => {}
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

    pub(super) fn pointer_left(&mut self) {
        if std::mem::replace(&mut self.near, false) {
            self.comings.pointer(false, Instant::now());
            self.wake();
        }
        self.reach();
    }

    fn down(&mut self) {
        // The bar takes the keyboard from nobody: a menu does not hear of it.
        let flyout = self.desk.flyout.as_ref().map(|flyout| flyout.id.clone());
        let gauge = self.desk.gauge.as_ref().map(|gauge| gauge.id.clone());
        self.desk.closed = flyout.or(gauge);
        self.close_panels();
        let Some(from) = self.on_bar() else { return };
        self.hint.hide();
        self.hint_at = None;
        let id = self
            .over
            .and_then(|at| self.shown.get(at))
            .map(|shown| shown.tile.id.clone());
        if self.page.open {
            // Pressing outside a panel closes it.
            let _ = self
                .app
                .emit("booki://bar-act", json!({ "do": "close", "id": id }));
        }
        self.press = Some(Press {
            id,
            from,
            since: Instant::now(),
            drag: None,
            edge: false,
        });
        self.see_guest();
        self.wake();
        if let Some(at) = self.over {
            self.paint_tile(at);
        }
    }

    pub(super) fn pressed(&self, at: usize) -> bool {
        self.press
            .as_ref()
            .is_some_and(|press| press.id.as_deref() == Some(self.shown[at].tile.id.as_str()))
            && self.over == Some(at)
    }

    fn up(&mut self, held: Held) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.edge {
            self.tell_edge("edgeEnd", false);
            self.reach();
            return;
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
        self.see_guest();
        if let Some(at) = self.over {
            self.paint_tile(at);
        }
        self.wake();
    }

    /// While the button is down: the start of a drag, or a long press.
    pub(super) fn hold(&mut self) {
        let (Some(at), Some(press)) = (self.on_bar(), &self.press) else {
            return;
        };
        let moved = (at[0] - press.from[0]).hypot(at[1] - press.from[1]);
        if press.drag.is_some() {
            self.drag(at);
            return;
        }
        if press.edge {
            self.tell_edge("edgeAt", false);
            return;
        }
        let Some(id) = press.id.clone() else {
            // The bar itself: it goes to another edge. The page shows where,
            // and hears of the hand from here, which has the button.
            if moved > 20.0 {
                if let Some(press) = &mut self.press {
                    press.edge = true;
                }
                self.ask("edge", json!({}));
            }
            return;
        };
        let tile = self.shown.iter().position(|shown| shown.tile.id == id);
        let Some(tile) = tile.filter(|_| !id.is_empty()) else {
            return;
        };
        if moved < 6.0 {
            let rests = !matches!(self.shown[tile].tile.face, Face::Line);
            if rests && press.since.elapsed() > LONG_PRESS {
                self.press = None;
                self.hands.let_go();
                self.ask("edit", json!({}));
            }
            return;
        }
        let place = self.shown[tile].place;
        let [along, across] = self.along(press.from);
        let grab = [along - place.at, across - self.layout.pad[1]];
        if let Some(press) = &mut self.press {
            press.drag = Some(Drag {
                grab,
                at,
                armed: None,
                groups: false,
                leaves: false,
                away: false,
            });
        }
        // Over the others.
        if let Ok(children) = self.row.Children() {
            let visual = &self.shown[tile].visual;
            let _ = children.Remove(visual);
            let _ = children.InsertAtTop(visual);
        }
        let _ = self.shown[tile].visual.SetOpacity(0.92);
        self.drag(at);
    }

    pub(super) fn dragged(&self) -> Option<(usize, &Drag)> {
        let press = self.press.as_ref()?;
        let drag = press.drag.as_ref()?;
        let id = press.id.as_deref()?;
        let at = self.shown.iter().position(|shown| shown.tile.id == id)?;
        Some((at, drag))
    }

    /// How far a point is from the bar, towards the middle of the screen.
    fn pulled(&self, [x, y]: [f32; 2]) -> f32 {
        let depth = self.layout.depth;
        match self.cfg.edge.as_str() {
            "top" => y - depth,
            "left" => x - depth,
            "right" => -x,
            _ => -y,
        }
    }

    fn drag(&mut self, at: [f32; 2]) {
        let Some((moved, _)) = self.dragged() else {
            return;
        };
        let words = words(native_text::current());
        let far = self.pulled(at);
        let leaves = far > 44.0 && far < 150.0;
        let along = self.along(at)[0];
        let kind = |id: &str| {
            let pin = self.cfg.pinned.iter().find(|pin| pin.id == id);
            pin.map_or("", |pin| pin.kind.as_str())
        };
        let mine = self.shown[moved].tile.id.clone();
        let joins = matches!(kind(&mine), "app" | "widget" | "folder" | "action");
        let others: Vec<_> = self
            .shown
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != moved)
            .map(|(_, shown)| {
                let other = match kind(&shown.tile.id) {
                    _ if !joins => Other::Closed,
                    "" | "separator" | "trash" => Other::Closed,
                    "group" => Other::Group,
                    _ => Other::Pair,
                };
                (shown.place, other)
            })
            .collect();
        let index = |other: usize| other + usize::from(other >= moved);
        let armed = self
            .dragged()
            .and_then(|(_, drag)| drag.armed.clone())
            .filter(|_| far <= 30.0);
        // Only one that already said what it would do holds the hand.
        let holds = self.dragged().is_some_and(|(_, drag)| drag.groups);
        let armed_at = armed.as_ref().filter(|_| holds).and_then(|(id, _)| {
            let at = self.shown.iter().position(|shown| shown.tile.id == *id)?;
            Some(at - usize::from(at > moved))
        });
        let mut next = (None, false);
        let mut hint: Option<(usize, String)> = None;
        if leaves {
            hint = Some((moved, words.get("m.remove").into()));
        } else if far <= 30.0 {
            match aim(along, &others, armed_at) {
                Aim::With(other) => {
                    let into = index(other);
                    let id = self.shown[into].tile.id.clone();
                    let since = armed
                        .filter(|(was, _)| *was == id)
                        .map_or_else(Instant::now, |(_, since)| since);
                    let group = others[other].1 == Other::Group;
                    let groups = group || since.elapsed() > GROUPS;
                    if groups {
                        let name = &self.shown[into].tile.name;
                        let says = if group {
                            words.with("drop.addTo", "name", name)
                        } else {
                            words.get("drag.makeGroup").into()
                        };
                        hint = Some((into, says));
                    }
                    next = (Some((id, since)), groups);
                }
                Aim::Before(place) => self.move_tile(moved, place),
            }
        }
        if let Some(drag) = self.press.as_mut().and_then(|press| press.drag.as_mut()) {
            (drag.armed, drag.groups) = next;
            (drag.at, drag.leaves, drag.away) = (at, leaves, far > 30.0);
        }
        match hint {
            Some((at, text)) => self.show_hint(at, &text, ""),
            None => self.hint.hide(),
        }
        let target = self
            .dragged()
            .filter(|(_, drag)| drag.groups)
            .and_then(|(_, drag)| drag.armed.as_ref().map(|(id, _)| id.clone()))
            .and_then(|id| self.shown.iter().position(|shown| shown.tile.id == id));
        self.light(target);
    }

    /// Light the tile something would go into.
    pub(super) fn light(&mut self, target: Option<usize>) {
        let was = std::mem::replace(&mut self.target, target);
        if was != target {
            for at in [was, target].into_iter().flatten() {
                self.paint_tile(at);
            }
        }
    }

    /// Put a tile somewhere else; the others slide to their new places.
    fn move_tile(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let tile = self.shown.remove(from);
        self.shown.insert(to, tile);
        let lengths: Vec<_> = self.shown.iter().map(|shown| shown.tile.length).collect();
        let places = self.arrange(&lengths).places;
        for (shown, place) in self.shown.iter_mut().zip(&places) {
            shown.shift += shown.place.at - place.at;
            shown.place = *place;
        }
        self.layout.places = places;
        self.new_wave();
    }

    fn drop_tile(&mut self, id: String, drag: Drag) {
        self.hint.hide();
        self.light(None);
        if let Some(shown) = self.shown.iter_mut().find(|shown| shown.tile.id == id) {
            let _ = shown.visual.SetOpacity(1.0);
            // It goes from the hand to its place.
            let along = if matches!(self.cfg.edge.as_str(), "left" | "right") {
                drag.at[1]
            } else {
                drag.at[0]
            };
            shown.shift = along + self.scroll - drag.grab[0] - shown.place.at;
        }
        if drag.leaves {
            self.put_back();
            let link = self
                .cfg
                .pinned
                .iter()
                .any(|pin| pin.id == id && pin.path.to_lowercase().ends_with(".lnk"));
            let back = words(native_text::current()).get("shortcut.back");
            let back = Button::new("external", back, Act::BackToDesktop(id.clone()));
            self.remove(&id, link.then_some(back));
        } else if drag.away {
            self.put_back();
        } else if let (true, Some((into, _))) = (drag.groups, drag.armed) {
            self.put_back();
            self.merge(&id, &into);
        } else {
            let order: Vec<String> = self
                .shown
                .iter()
                .map(|shown| shown.tile.id.clone())
                .filter(|id| !id.is_empty())
                .collect();
            let before: Vec<&str> = self
                .cfg
                .pinned
                .iter()
                .map(|pin| pin.id.as_str())
                .filter(|id| order.iter().any(|other| other == id))
                .collect();
            if before != order {
                let saved = config::update(|cfg| {
                    rearrange(&mut cfg.pinned, &order);
                    Ok(())
                });
                match saved {
                    Ok(_) => {
                        let _ = self.app.emit("booki://config-changed", ());
                    }
                    Err(error) => log::warn!("bar: the new order was not saved: {error}"),
                }
            }
            self.put_back();
        }
    }

    /// Everything where the settings say.
    fn put_back(&mut self) {
        for shown in &self.shown {
            let _ = shown.visual.SetOpacity(1.0);
        }
        self.light(None);
        self.hint.hide();
        self.refresh();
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
            shown.place.at,
            self.layout.pad[1],
            shown.place.length,
            self.layout.size,
        ];
        let buttons = match &shown.tile.face {
            Face::Card(card) => match &card.body {
                cards::Body::Player { .. } => draw::player_buttons(place, self.layout.size, true),
                _ => return None,
            },
            Face::Wide { actions, .. } => draw::wide_buttons(place, self.layout.size, actions),
            _ => return None,
        };
        let hit = |&(_, [x, y, w, h]): &(&'static str, [f32; 4])| {
            along >= x && along < x + w && across >= y && across < y + h
        };
        buttons.into_iter().find(hit).map(|(what, _)| what)
    }

    fn act(&mut self, at: usize, held: Held) {
        let Some(tile) = self.shown.get(at).map(|shown| shown.tile.clone()) else {
            return;
        };
        self.hint.hide();
        if let Face::Welcome = tile.face {
            return self.ask("add", json!({}));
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
        let keys = json!({ "id": pin.id, "shift": held.shift, "ctrl": held.ctrl });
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
                spawn(crate::settings_window::open_settings(self.app.clone()));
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
            "widget" => {
                if self.desk.closed.take().as_ref() == Some(&pin.id) {
                    return;
                }
                let anchor = self.beside_tile(Some(at));
                let keyboard = self.focus.is_some();
                if !self.open_gauge(&pin.id, anchor, keyboard) {
                    self.ask("open", keys);
                }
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
        if !waiting.is_empty() {
            crate::windows_commands::dismiss_attention(waiting);
        }
        if held.shift && held.ctrl {
            return self.launch(pin, Some("runas"));
        }
        if held.shift || !self.cfg.focus_if_running || windows.is_empty() {
            return self.launch(pin, None);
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
        let Some(pin) = pin.filter(|pin| !pin.path.is_empty()) else {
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
        if widget == "volume" || (widget == "media" && style.on("scrollVolume")) {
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
        } else if held.ctrl {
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
            beside,
            &self.cfg.edge,
            self.area,
        );
        if let Err(error) = shown {
            log::debug!("bar: {error}");
        }
    }

    /// The name of what is in the hand, by it.
    pub(super) fn show_name_at_pointer(&mut self, name: &str) {
        let (Some([x, y]), Some(skin)) = (pointer_at(), &self.skin) else {
            return;
        };
        let at = [x as f32, y as f32 - 14.0 * self.scale];
        let shown = self.hint.show(
            &self.paint,
            skin,
            self.scale,
            [name, ""],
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
        if self.press.is_some() || self.focus.is_some() {
            return;
        }
        let now = Instant::now();
        let speaks = self.over.filter(|&at| {
            !matches!(self.shown[at].tile.face, Face::Line)
                && !self.page.open
                && !self.guest
                && !self.desk.busy()
        });
        // The first waits for a hand that rests; after it, the next one comes
        // at once.
        if self.hint.shows() {
            self.warm = now + Duration::from_millis(500);
        }
        self.hint_at =
            speaks.map(|_| now + Duration::from_millis(if now < self.warm { 40 } else { 400 }));
        // What opens a panel has its page ready by the time it is pressed.
        let opens = speaks.is_some_and(|at| {
            let pin = self.pin(&self.shown[at].tile.id);
            pin.is_some_and(|pin| {
                pin.kind == "widget" && !super::gauge::has(cards::widget_of(&pin))
            })
        });
        self.prepare_at = opens.then(|| now + Duration::from_millis(140));
        if speaks.is_none() || now >= self.warm {
            self.hint.hide();
        }
    }

    fn see_hint(&mut self, now: Instant) {
        if !self.hint_at.is_some_and(|at| now >= at) {
            return;
        }
        self.hint_at = None;
        if let Some(at) = self
            .over
            .filter(|_| self.press.is_none() && !self.guest && !self.desk.busy())
        {
            let (name, detail) = self.hint_of(at);
            self.show_hint(at, &name, &detail);
        }
    }

    fn repaint(&self, id: &str) {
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
            Call::Tuck => {
                if self.comings.out() {
                    let next = self.comings.toggle(now);
                    self.follow(next);
                }
            }
            Call::Done => {
                self.comings.done(now);
            }
            Call::Open(what, more) => {
                let next = self.comings.summon(now);
                self.follow(next);
                if self.comings.out() {
                    match what {
                        "launcher" => self.open_hunt(),
                        _ => self.ask(what, more),
                    }
                }
            }
            Call::NotchPreview => {
                self.notch.preview(&self.app, &self.cfg.edge);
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
        let keys = json!({ "id": id });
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
                if !self.open_gauge(id, anchor, false) {
                    self.ask("open", keys);
                }
                return;
            }
            return self.open_flyout(id, anchor, false);
        }
        match self.shown.iter().position(|shown| shown.tile.id == id) {
            Some(at) if on_bar => self.act(at, held),
            _ if pin.kind == "action" => self.ask("open", keys),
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

/// Start a program off the bar's thread; the page says it when it fails.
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
