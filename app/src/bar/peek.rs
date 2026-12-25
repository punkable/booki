//! The notch's card on the screen: when it opens and goes, what is done in it
//! and the files that are let go on it.
use super::acts::pointer_at;
use super::card::{self, Agent, Kept};
use super::desk::Anchor;
use super::hands::Held;
use super::panel::{Panel, Used};
use super::pill::Sight;
use super::screen::{cover_of, Stage};
use super::sheet::{Act, Menu};
use super::words::words;
use crate::host::spawn;
use crate::native_text;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// It opens small; staying on it brings the rest.
const MORE: Duration = Duration::from_millis(450);
/// Read for this long it was welcome; gone before that, in the way.
const READ: Duration = Duration::from_millis(1600);
const GLANCED: Duration = Duration::from_millis(700);
const GOES: Duration = Duration::from_millis(180);
/// Files that stay over the dock's side bring it out.
const TO_DOCK: Duration = Duration::from_millis(350);
const TICK: Duration = Duration::from_millis(500);
/// A card is all there in this long.
const COMES: Duration = Duration::from_millis(200);

pub(super) struct Card {
    small: bool,
    opened: Instant,
    /// Something in it was used.
    used: bool,
    leaves: Option<Instant>,
    /// Files are over it, and since when on the dock's side.
    files: Option<Option<Instant>>,
    ticked: Instant,
}

impl Stage {
    /// Where the card goes: over the notch, by the edge it stands at.
    fn card_place(&self, size: [f32; 2]) -> Anchor {
        let scale = self.panel_scale();
        let [w, h] = size.map(|side| side * scale);
        let [x, y, fw, fh] = self.notch.frame();
        let pad = 6.0 * scale;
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
            let desk = &mut self.desk;
            let grows = desk.card.as_ref().filter(|card| card.shown && !card.calm);
            if grows.is_some_and(|card| card.sheet.size != sheet.size) {
                // Another card comes over this one, that leaves when it is
                // there: one that changes its size was seen to jump.
                std::mem::swap(&mut desk.card, &mut desk.card_before);
                if let Some(card) = &mut desk.card {
                    card.hide();
                }
                desk.card_goes_at = Some(Instant::now() + COMES);
            }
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
                used: false,
                leaves: None,
                files: None,
                ticked: now,
            });
            // Under its card until that is there.
            self.notch_goes_at = Some(now + Duration::from_millis(90));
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
                crate::notch_manners::learnt(&sight.place, sight.screen, welcome);
            }
        }
        self.desk.card_goes_at = None;
        for card in [&mut self.desk.card, &mut self.desk.card_before]
            .into_iter()
            .flatten()
        {
            card.hide();
        }
        self.pictures.forget_thumbs();
        self.notch.covered(false);
        self.wake();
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
        let next = self.comings.summon(Instant::now());
        self.follow(next);
    }

    /// While it is open. True when it does not have to be looked at each frame.
    pub(super) fn step_card(&mut self) -> bool {
        let now = Instant::now();
        let Some(panel) = self.desk.card.as_ref().filter(|card| card.shown) else {
            return true;
        };
        let over = panel.over_it();
        let seeking = panel.pressed();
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
            if open.small && now >= open.opened + MORE {
                open.small = false;
                self.show_card();
            }
        } else if now >= *open.leaves.get_or_insert(now + GOES) {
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
        match act {
            Act::Seek => {
                let part = self.desk.card.as_ref().and_then(|card| card.part(at));
                let to = part.and_then(|part| self.notch.sight.seek(part, Instant::now()));
                self.show_card();
                let still = self.desk.card.as_ref().is_some_and(Panel::pressed);
                // Asked for once, where it is let go.
                if let Some(to) = to.filter(|_| !still) {
                    spawn(crate::media::media_seek(to));
                }
            }
            Act::Song(what) => {
                self.press_button("", what);
                self.show_card();
            }
            Act::CancelDownload(id) => {
                crate::plugin_tools::plugin_cancel_download(id);
            }
            // All of them are only to be dragged.
            Act::Close => {}
            Act::Untray(None) => {
                let all = self.notch.sight.tray.iter().map(|file| file.path.clone());
                let all = all.collect();
                spawn(crate::file_tray::tray_remove(self.app, all));
                self.close_card();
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
            spawn(crate::file_tray::tray_remove(self.app, paths));
        }
        self.close_card();
    }

    pub(super) fn hear_agents(&mut self, value: &Value) {
        let now = crate::clock::now_ms();
        let all = value
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![value.clone()]);
        for (provider, agent) in all.iter().filter_map(|one| Agent::read(one, now)) {
            let agents = &mut self.notch.sight.agents;
            agents.retain(|known| known.provider != provider);
            agents.extend(agent);
        }
    }

    pub(super) fn hear_tray(&mut self, value: &Value) {
        let all = value.as_array().into_iter().flatten();
        let read = |file: &Value| {
            Some(Kept {
                path: file["path"].as_str()?.into(),
                name: file["name"].as_str()?.into(),
                folder: file["folder"] == json!(true),
            })
        };
        self.notch.sight.tray = all.filter_map(read).collect();
    }
}

pub(super) const RADIUS: f32 = card::RADIUS;
