//! The bar and the notch come out and go, and what is due at each moment.
use super::acts::{ANSWERS, UPDATES};
use super::comings::{Habit, Move};
use super::notes::Note;
use super::screen::Stage;
use super::words::words;
use crate::config::PinnedApp;
use crate::{dock_window, native_text, FULLSCREEN_BLACKOUT};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

/// Going into the edge takes this long.
const LEAVES: Duration = Duration::from_millis(183);

impl Stage {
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

    pub(super) fn say_out(&self) {
        let _ = self.app.emit("booki://bar-out", self.comings.out());
    }

    pub(super) fn hide_notch(&mut self) {
        self.close_card();
        self.notch.stand(&self.app, false, &self.cfg.edge);
        if let Some(page) = self.app.get_webview_window("notch") {
            let _ = page.hide();
        }
        crate::resting::changed();
    }

    pub(super) fn show_notch(&mut self) {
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

    pub(super) fn tuck(&mut self) {
        self.hint.hide();
        self.hands.hide();
        self.slide(false);
        self.leaves_at = Some(Instant::now() + LEAVES);
        self.over = None;
        self.near = false;
        self.guest_until = None;
        self.say_out();
    }

    pub(super) fn leave_now(&mut self) {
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
}
