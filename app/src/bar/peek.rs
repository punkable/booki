//! The notch's card on the screen: when it opens and goes, what is done in it
//! and the files that are let go on it.
use super::acts::pointer_at;
use super::card;
use super::desk::Anchor;
use super::hands::Held;
use super::panel::{Panel, Used};
use super::pill::Sight;
use super::screen::{cover_of, Stage};
use super::sheet::{Act, Menu};
use super::words::words;
use crate::host::spawn;
use crate::native_text;
use std::time::{Duration, Instant};

/// It opens small; staying on it brings the rest.
const MORE: Duration = Duration::from_millis(450);
/// Read for this long it was welcome; gone before that, in the way.
const READ: Duration = Duration::from_millis(1600);
const GLANCED: Duration = Duration::from_millis(700);
const LEAVES: Duration = Duration::from_millis(140);
/// Files that stay over the dock's side bring it out.
const TO_DOCK: Duration = Duration::from_millis(350);
const TICK: Duration = Duration::from_millis(500);
/// Nobody reads it and clicks in less: that click was for the notch, that was
/// there when the hand went for it.
const SETTLES: Duration = Duration::from_millis(400);
/// It asks whether a download is to be stopped for this long.
const ASKS: Duration = Duration::from_secs(4);

pub(super) struct Card {
    small: bool,
    pub(super) opened: Instant,
    /// Since when what is in it is where it is.
    settled: Instant,
    /// Its bar is being taken along.
    slides: bool,
    /// Something in it was used.
    used: bool,
    leaves: Option<Instant>,
    /// Files are over it, and since when on the dock's side.
    files: Option<Option<Instant>>,
    ticked: Instant,
}

impl Card {
    pub(super) fn small(&self) -> bool {
        self.small
    }
}

impl Stage {
    /// Where the card goes: over the notch, by the edge it stands at.
    fn card_place(&self, size: [f32; 2]) -> Anchor {
        let scale = self.panel_scale();
        let [w, h] = size.map(|side| side * scale);
        let pad = 6.0 * scale;
        if self.out {
            // Beside the dock, and not on it.
            let [x, y, bw, bh] = self.bar;
            let gap = 10.0 * scale;
            let (middle, end) = (x + bw / 2.0 - w / 2.0, y + bh / 2.0 - h / 2.0);
            return Anchor::Corner(match self.cfg.edge.as_str() {
                "top" => [middle, y + bh + gap],
                "left" => [x + bw + gap, end],
                "right" => [x - w - gap, end],
                _ => [middle, y - h - gap],
            });
        }
        let [x, y, fw, fh] = self.notch.frame();
        let (middle, end) = (x + fw / 2.0 - w / 2.0, y + fh / 2.0 - h / 2.0);
        Anchor::Corner(match self.cfg.edge.as_str() {
            "top" => [middle, y + pad],
            "left" => [x + pad, end],
            "right" => [x + fw - w - pad, end],
            _ => [middle, y + fh - h - pad],
        })
    }

    fn show_card(&mut self) {
        let Some(open) = &self.desk.card_open else {
            return;
        };
        let words = words(native_text::current());
        let sheet = match open.files {
            Some(towards) => Sight::places(words, Some(towards.is_some())),
            None => self.notch.sight.card(
                words,
                Instant::now(),
                crate::clock::now_ms(),
                &self.said_at,
                cover_of(self.around.readings.media.as_ref()),
                open.small,
                self.desk.blip,
            ),
        };
        let same = self
            .desk
            .card
            .as_ref()
            .is_some_and(|card| card.shown && card.sheet == sheet);
        if !same {
            let anchor = self.card_place(sheet.size);
            if self.desk.card.is_none() {
                self.desk.card = Panel::new(&self.paint, true).ok();
                if let Some(card) = &mut self.desk.card {
                    card.of_notch = true;
                    let window = card.window().0 as isize;
                    crate::win::set_capture_visible(window, self.cfg.capture_visible);
                }
            }
            self.present(|desk| &mut desk.card, sheet, anchor, (true, false));
        }
    }

    /// It goes, and the notch or the dock is there.
    pub(super) fn card_goes(&mut self) {
        if let Some(card) = self.desk.card.as_mut().filter(|card| card.shown) {
            card.hide();
        }
        let after = match self.world.animations {
            true => super::motion::GOES / 2,
            false => Duration::ZERO,
        };
        self.uncover_at = Some(Instant::now() + after);
        self.wake();
    }

    /// The hand is on the dock that is out, or between it and the card.
    fn uses_dock(&self, card: &Panel) -> bool {
        let Some([px, py]) = pointer_at().filter(|_| self.out) else {
            return false;
        };
        let near = super::motion::union(self.bar, card.frame());
        let on = |[x, y, w, h]: [f32; 4]| {
            let (px, py) = (px as f32, py as f32);
            px >= x && px < x + w && py >= y && py < y + h
        };
        on(near) || self.near
    }

    /// In its other place: beside the dock, or on the notch.
    pub(super) fn show_card_anew(&mut self) {
        let sheet = self.desk.card.as_ref().map(|card| card.sheet.clone());
        if let Some(sheet) = sheet {
            let anchor = self.card_place(sheet.size);
            self.present(|desk| &mut desk.card, sheet, anchor, (true, false));
        }
    }

    pub(super) fn open_card(&mut self, small: bool) {
        let now = Instant::now();
        if self.desk.card_open.is_none() {
            self.look_for_partners();
            self.desk.card_open = Some(Card {
                small,
                opened: now,
                settled: now,
                slides: false,
                used: false,
                leaves: None,
                files: None,
                ticked: now,
            });
            // Under its card until that is there.
            self.uncover_at = None;
            self.notch_goes_at = Some(now + Duration::from_millis(50));
        }
        self.show_card();
    }

    pub(super) fn close_card(&mut self) {
        let Some(open) = self.desk.card_open.take() else {
            return;
        };
        if open.files.is_none() {
            let lasted = open.opened.elapsed();
            let welcome = if open.used || lasted >= READ {
                Some(true)
            } else if lasted < GLANCED {
                Some(false)
            } else {
                None
            };
            if welcome.is_some() {
                let sight = &self.notch.sight;
                crate::notch_manners::learnt(sight.place, sight.screen, welcome);
            }
        }
        self.card_into = None;
        self.card_goes();
        self.pictures.forget_thumbs();
    }

    /// Files came over the notch, or went.
    pub(super) fn files_on_notch(&mut self, over: bool) {
        if !over {
            // Let go on it, or taken away: either way there is a new look.
            return self.close_card();
        }
        if !self.notch.sight.takes_files() {
            // With no room for two places they go straight on to the dock.
            return self.dock_comes();
        }
        self.close_card();
        self.open_card(false);
        if let Some(open) = &mut self.desk.card_open {
            open.files = Some(None);
        }
        self.show_card();
        self.wake();
    }

    fn dock_comes(&mut self) {
        self.close_card();
        self.called = pointer_at().zip(Some(Instant::now()));
        let next = self.comings.summon(Instant::now());
        self.follow(next);
    }

    /// While it is open. True when it does not have to be looked at each frame.
    pub(super) fn step_card(&mut self) -> bool {
        let now = Instant::now();
        let Some(panel) = self.desk.card.as_ref().filter(|card| card.shown) else {
            return true;
        };
        // The dot that was opened stays while the dock beside it is used.
        let over = panel.over_it() || self.uses_dock(panel);
        let seeking = panel.pressed();
        let on_key = panel.over_key();
        let Some(open) = &mut self.desk.card_open else {
            return true;
        };
        if let Some(towards) = open.files {
            let [x, _, w, _] = panel.frame();
            let right = pointer_at().is_some_and(|[px, _]| px as f32 >= x + w / 2.0);
            let next = right.then(|| towards.unwrap_or(now));
            open.files = Some(next);
            if next.is_some_and(|since| now >= since + TO_DOCK) {
                self.dock_comes();
            } else if next.is_some() != towards.is_some() {
                self.show_card();
            }
            return false;
        }
        if over || seeking {
            open.leaves = None;
            // Not under a hand that is about to press one of its buttons.
            if open.small && now >= open.opened + MORE && !seeking && !on_key {
                (open.small, open.settled) = (false, now);
                self.show_card();
            }
        } else if now >= *open.leaves.get_or_insert(now + LEAVES) {
            self.close_card();
            return true;
        }
        if let Some(open) = &mut self.desk.card_open {
            if now >= open.ticked + TICK && !seeking {
                open.ticked = now;
                self.show_card();
            }
        }
        false
    }

    pub(super) fn card_hands(&mut self) {
        let Some(card) = &mut self.desk.card else {
            return;
        };
        for used in card.hear(&self.paint) {
            if let Some(open) = &mut self.desk.card_open {
                open.used |= !matches!(used, Used::Close | Used::Away);
            }
            match used {
                Used::Blank => self.dock_comes(),
                Used::Menu(None) => {
                    self.dock_comes();
                    self.open_menu(Menu::Dock, self.middle_of_bar(), false);
                }
                Used::Act(at, act, held) => self.use_in_card(at, act, held),
                Used::Take(at) => self.take_from_tray(at),
                _ => {}
            }
        }
    }

    fn use_in_card(&mut self, at: usize, act: Act, held: Held) {
        let now = Instant::now();
        let card = self.desk.card.as_ref();
        let still = card.is_some_and(Panel::pressed);
        let dragged = card.is_some_and(Panel::dragged);
        let part = card.and_then(|card| card.part(at));
        let Some(open) = &mut self.desk.card_open else {
            return;
        };
        open.slides |= act == Act::Seek && dragged;
        let slides = open.slides && (still || std::mem::take(&mut open.slides));
        let soon = open.settled.elapsed() < SETTLES;
        // A click that was for the notch, or on a bar that is only dragged.
        if !slides && (soon || act == Act::Seek) {
            if !still {
                super::motion::told(|| format!("a click on the notch, and not {act:?}"));
                self.dock_comes();
            }
            return;
        }
        match act {
            Act::Seek => {
                let to = part.and_then(|part| self.notch.sight.seek(part, Instant::now()));
                self.show_card();
                // Asked for once, where it is let go.
                if let Some(to) = to.filter(|_| !still) {
                    super::motion::told(|| format!("what plays is taken to {to}"));
                    spawn(crate::media::media_seek(to));
                }
            }
            Act::Song(what) => {
                self.press_button("", what);
                self.show_card();
            }
            Act::CancelDownload(_) if self.notch.sight.stops.is_none_or(|until| until < now) => {
                self.notch.sight.stops = Some(now + ASKS);
                self.show_card();
            }
            Act::CancelDownload(id) if id == crate::updates::JOB => crate::updates::stop(),
            Act::CancelDownload(id) => {
                crate::plugin_tools::plugin_cancel_download(id);
            }
            // All of them are only to be dragged.
            Act::Close => {}
            Act::Untray(None) => {
                let all = self.notch.sight.tray.iter().map(|file| file.path.clone());
                let all: Vec<String> = all.collect();
                spawn(crate::file_tray::tray_remove(all.clone()));
                self.close_card();
                self.offer_tray(all);
            }
            act => {
                self.close_card();
                self.run(act, held);
            }
        }
    }

    /// Files go from the tray into another program, and leave it.
    fn take_from_tray(&mut self, at: usize) {
        let Some(card) = &mut self.desk.card else {
            return;
        };
        let id = card.sheet.cells.get(at).map(|cell| cell.id.clone());
        card.let_go();
        let Some(id) = id else { return };
        let all = self.notch.sight.tray.iter().map(|file| file.path.clone());
        let paths: Vec<String> = all.filter(|path| id == "*" || *path == id).collect();
        let window = card.window().0 as isize;
        if super::folders::drag_out(window, paths.clone()) {
            spawn(crate::file_tray::tray_remove(paths));
        }
        self.close_card();
    }
}

pub(super) const RADIUS: f32 = card::RADIUS;
