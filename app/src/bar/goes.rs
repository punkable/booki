//! The bar and the notch come out and go, and what is due at each moment.
use super::comings::{Habit, Move};
use super::notes::{Note, Tone};
use super::panel::Panel;
use super::screen::Stage;
use super::words::words;
use crate::config::PinnedApp;
use crate::{native_text, FULLSCREEN_BLACKOUT};
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// So long after something opened or changed, what was drawn for it and has
/// not been since is given back.
const TRIMS: Duration = Duration::from_secs(10);
pub(super) fn trims() -> Instant {
    Instant::now() + TRIMS
}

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
            }
            Some(Move::Return { out }) => {
                FULLSCREEN_BLACKOUT.store(false, Ordering::Relaxed);
                self.low = false;
                if out {
                    self.come_out();
                } else {
                    self.show_notch();
                }
            }
        }
    }

    pub(super) fn hide_notch(&mut self) {
        self.close_card();
        self.notch.stand(false, &self.cfg.edge, false);
    }

    /// The dot, opened to be read, is there while the dock is used.
    fn stays_open(&self) -> bool {
        let read = self
            .desk
            .card_open
            .as_ref()
            .is_some_and(|open| !open.small());
        read && self.notch.sight.shape == super::pill::Shape::Dot
    }

    /// The same place along the edge, as deep as the bar.
    fn in_bar(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let [bx, by, bw, bh] = self.bar;
        match self.vertical() {
            true => [bx, y.max(by), bw, h.min(bh)],
            false => [x.max(bx), by, w.min(bw), bh],
        }
    }

    pub(super) fn show_notch(&mut self) {
        self.notch_stands(false);
    }

    fn notch_stands(&mut self, at_once: bool) {
        if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
            self.notch.stand(true, &self.cfg.edge, at_once);
            self.wake();
        }
    }

    pub(super) fn notch_hands(&mut self) {
        use super::notch::Wish;
        let delay = Duration::from_millis(u64::from(self.cfg.reveal_delay));
        let mut wishes = self.notch.hear(delay);
        wishes.extend(self.notch.due(Instant::now()));
        for wish in wishes {
            let now = Instant::now();
            match wish {
                Wish::Dock => {
                    self.called = super::acts::pointer_at().zip(Some(now));
                    let next = self.comings.summon(now);
                    self.follow(next);
                }
                Wish::Beckon => {
                    self.called = super::acts::pointer_at().zip(Some(now));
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
                Wish::Edge(edge) => {
                    self.set_edge(edge, None);
                }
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
        // On its way before it is on the screen: the other way round it was
        // seen in its place for an instant, and then coming to it.
        // They are one: an open notch turns into the dock. Only the dot, opened
        // to be read, stays beside it.
        let card = self.desk.card.as_ref().filter(|card| card.shown);
        let card = card.map(|card| card.frame());
        let stays = card.is_some() && self.stays_open();
        self.card_into = card.filter(|_| !stays).map(|at| self.in_bar(at));
        let flows = self.flow(true).is_some();
        // With nothing moving it is the same: one goes when the other is there.
        let waits = flows || !self.world.animations;
        if !flows {
            self.settle_body();
            self.slide(true);
        }
        self.settle_window();
        if waits {
            // Windows shows what is new a moment later: until then the notch
            // it comes out of is still there, or there would be nothing.
            if !stays {
                self.close_card();
            }
            self.notch_goes_at = Some(Instant::now() + Duration::from_millis(60));
        } else if !stays {
            self.hide_notch();
        }
        if stays {
            self.show_card_anew();
        }
        self.move_note();
        self.room_in_prefs();
        // The pointer may already be where it comes out.
        self.wake();
    }

    pub(super) fn tuck(&mut self) {
        self.hint.hide();
        self.hands.hide();
        self.notch_goes_at = None;
        // The dock goes back into the notch: there is one of them.
        self.close_card();
        let leaves = self.flow(false).unwrap_or_else(|| {
            self.settle_body();
            let long = self.slide(false);
            match self.world.animations {
                // And one picture of the screen, so that all of it is seen.
                true => long + Duration::from_millis(17),
                false => Duration::ZERO,
            }
        });
        self.leaves_at = Some(Instant::now() + leaves);
        self.over = None;
        self.near = false;
    }

    pub(super) fn leave_now(&mut self) {
        self.leaves_at = None;
        self.out = false;
        self.monitor.close();
        self.follow_readings();
        super::OUT.store(false, Ordering::Release);
        self.near = false;
        self.hint.hide();
        self.settle_window();
        self.see_busy();
        self.room_in_prefs();
    }

    /// Settings as large as the screen end where the dock begins, or not.
    fn room_in_prefs(&mut self) {
        if self.cfg.auto_hide_mode != "edge" && self.desk.prefs.is_some() {
            self.show_prefs(Some(false));
        }
    }

    /// Whether the dock is being changed: by her, or in Settings. It is not to
    /// leave in the middle of it, nor before how it is left was seen.
    pub(super) fn see_changes(&mut self, now: Instant) {
        const HERS: Duration = Duration::from_secs(5);
        const MINE: Duration = Duration::from_millis(1200);
        // Not "dock": there is chosen when it hides, and it is seen to.
        const PAGES: [&str; 4] = ["apps", "widgets", "appearance", "assistant"];
        let awaited = self.casts.is_some_and(|until| now < until);
        let hers = awaited || self.spell.is_some() || self.desk.chat.works();
        let mine = self.desk.prefs.as_ref().is_some_and(|open| {
            PAGES.contains(&open.state.page)
                && open.panel.has_keyboard()
                // Over what is read it would only be in the way.
                && !open.panel.is_under(self.bar)
        });
        let out = self.comings.out();
        let more = [
            (
                self.monitor.location == Some(true) && super::studio::panel(),
                MINE,
            ),
            (hers, HERS),
            (mine, MINE),
        ];
        let more = more.into_iter().find(|(yes, _)| *yes && out);
        self.comings.keep(more.map(|(_, more)| more), now);
        // Nothing says that another window came to the front.
        self.looks_at = more.map(|_| now + Duration::from_millis(600));
    }

    /// What was due by now. False when nothing was.
    pub(super) fn due(&mut self) {
        let now = Instant::now();
        if self.notch_goes_at.take_if(|at| now >= *at).is_some() {
            if self.out {
                self.notch.stand(false, &self.cfg.edge, false);
            } else if let Some(open) = &self.desk.card_open {
                // Not before its card is there, or there would be neither.
                let late = open.opened.elapsed() > Duration::from_millis(500);
                if late || self.desk.card.as_ref().is_some_and(|card| card.covers()) {
                    self.notch.covered(true);
                } else {
                    self.notch_goes_at = Some(now + Duration::from_millis(15));
                }
            } else if self.desk.in_notch {
                if self.desk.said().any(Panel::covers) {
                    self.notch.speaks(true);
                } else {
                    self.notch_goes_at = Some(now + Duration::from_millis(15));
                }
            }
        }
        if self.uncover_at.take_if(|at| now >= *at).is_some()
            && self.desk.card_open.is_none()
            && !self.desk.in_notch
        {
            self.notch.speaks(false);
            self.notch.covered(false);
            self.wake();
        }
        if self.trims_at.take_if(|at| now >= *at).is_some() {
            self.paint.trim(TRIMS / 2);
        }
        if self.leaves_at.is_some_and(|at| now >= at) {
            // What it flowed into is there before it goes: nothing blinks.
            let flowed = self.flows_until.is_some();
            if flowed && !self.notch.duty {
                self.notch_stands(true);
                self.step_notch(0.016);
                self.leaves_at = Some(now + Duration::from_millis(90));
                return;
            }
            self.leave_now();
            self.settle_body();
            if !flowed {
                self.show_notch();
            }
            self.move_note();
        } else if self.out
            && self.leaves_at.is_none()
            && self.flows_until.is_some_and(|at| now >= at)
        {
            self.settle_body();
        }
        if let Some((id, _)) = self.starting.take_if(|(_, at)| now >= *at) {
            self.repaint(&id);
        }
        self.see_changes(now);
        let next = self.comings.due(now);
        self.follow(next);
        self.due_notes(now);
        self.due_laters();
        self.due_gauge(now);
        self.due_flyout(now);
        self.due_menu(now);
        self.hint.due(now);
        if self.monitor.due.is_some_and(|at| at <= now) {
            self.sync_monitor()
        }
        self.tell_name(now);
        self.see_hint(now);
    }

    pub(super) fn next_due(&self) -> Option<Instant> {
        let now = Instant::now();
        [
            self.leaves_at,
            self.notch_goes_at,
            self.uncover_at,
            self.trims_at,
            self.flows_until,
            self.starting.as_ref().map(|(_, at)| *at),
            self.hint_at,
            self.notch.next(),
            self.desk.next(),
            self.gauge_due(),
            self.desk.fly_waits.map(|(at, _)| at),
            self.desk.menu_waits.as_ref().map(|(at, ..)| *at),
            self.hint.gone_at,
            self.monitor.due,
            self.comings.next(),
            self.looks_at,
            self.next_later(now),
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
        // Another window is in the notch's place, or left it.
        if self.notch.shows() {
            self.notch.moves(&self.cfg.edge);
            self.wake();
        }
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
        self.say(note.toned(Tone::Danger));
    }
}
