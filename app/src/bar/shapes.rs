//! The gallery of widgets on the dock: how it opens, and what is pressed in it
//! and on the bar meanwhile.
use super::cards::Sight;
use super::forms::{forms, wear};
use super::gallery::{target, theme, theme_of, Gallery, Shelf};
use super::hands::Held;
use super::panel::Used;
use super::screen::Stage;
use super::sheet::Act;
use super::words::words;
use super::{motion, pins};
use crate::config::PinnedApp;
use crate::native_text;
use std::time::Instant;

impl Stage {
    pub(super) fn gallery_open(&self) -> bool {
        self.desk.gallery.is_some()
    }

    /// Open it, at one widget of the dock when it is asked for from there.
    pub(super) fn open_gallery(&mut self, id: Option<String>) {
        self.close_panels();
        let next = self.comings.summon(Instant::now());
        self.follow(next);
        let pin = id.as_deref().and_then(|id| self.any_pin(id));
        self.desk.gallery = Some(Gallery {
            theme: pin.as_ref().map_or("clock", theme_of),
            pin: pin.map(|pin| pin.id),
            ..Default::default()
        });
        self.show_gallery();
        self.paint_all();
    }

    pub(super) fn close_gallery(&mut self) {
        if self.desk.gallery.take().is_none() {
            return;
        }
        if let Some(panel) = &mut self.desk.gallery_panel {
            panel.hide();
        }
        self.paint_all();
        self.see_busy();
    }

    pub(super) fn show_gallery(&mut self) {
        let Some(gallery) = &self.desk.gallery else {
            return;
        };
        let paint = &self.paint;
        let measure = |text: &str, size: f32, weight: i32| {
            paint.wide(text, super::paint::Type::new(size, weight))
        };
        let words = words(native_text::current());
        // What this PC says now, and for what it does not, what it would.
        let mut seen = super::prefs::widgets::example().clone();
        let own = &self.around.readings;
        seen.media = own.media.clone().or(seen.media);
        seen.volume = own.volume.or(seen.volume);
        seen.load = own.load.clone().or(seen.load);
        seen.battery = own.battery.filter(Option::is_some).or(seen.battery);
        seen.wifi = own.wifi.clone().or(seen.wifi);
        seen.coding = own.coding.clone();
        seen.copied = own.copied.clone();
        let devices = own.devices.clone();
        seen.devices = devices.filter(|all| !all.is_empty()).or(seen.devices);
        if own.past.len() > 6 {
            seen.past.clone_from(&own.past);
        }
        let known = own.weather.iter().filter(|(_, now)| now.is_ok());
        seen.weather
            .extend(known.map(|(at, now)| (at.clone(), now.clone())));
        seen.agenda.clone_from(&own.agenda);
        seen.song_at = own.song_at;
        let busy = super::day::things(&self.cfg.pinned, &seen.agenda, &self.said_at);
        let tells = if busy.is_empty() {
            super::prefs::widgets::examples()
        } else {
            self.cfg.pinned.as_slice()
        };
        let sheet = gallery.sheet(&Shelf {
            sight: Sight {
                now: self.said_at,
                words,
                seen: &seen,
                turn: 0,
                ignored: &self.cfg.ignored_updates,
                player: None,
                pins: tells,
                week_start: self.around.week_start,
            },
            pins: &self.cfg.pinned,
            tallest: self.tallest(),
            measure: &measure,
        });
        let anchor = self.middle_of_bar();
        self.present(
            |desk| &mut desk.gallery_panel,
            sheet,
            anchor,
            (false, false),
        );
    }

    pub(super) fn gallery_hands(&mut self) {
        let Some(panel) = &mut self.desk.gallery_panel else {
            return;
        };
        for used in panel.hear(&self.paint) {
            match used {
                Used::Wrote(text) => {
                    if let Some(gallery) = &mut self.desk.gallery {
                        gallery.query = text;
                    }
                    if let Some(panel) = &mut self.desk.gallery_panel {
                        panel.scroll_to(0.0);
                    }
                    self.show_gallery();
                }
                Used::Act(_, act, _) => self.use_gallery(act),
                Used::Close | Used::Away => self.close_gallery(),
                _ => {}
            }
        }
    }

    fn use_gallery(&mut self, act: Act) {
        let Some(gallery) = &mut self.desk.gallery else {
            return;
        };
        match act {
            Act::Shelf(id) => {
                if let Some(theme) = theme(id) {
                    gallery.theme = theme;
                }
                gallery.query.clear();
                gallery.adds = false;
                if let Some(panel) = &mut self.desk.gallery_panel {
                    panel.scroll_to(0.0);
                }
            }
            Act::Another(adds) => gallery.adds = adds,
            Act::Shape(widget, form) => {
                let Some(form) = forms(widget).iter().find(|one| one.key == form) else {
                    return;
                };
                let adds = gallery.adds;
                let mine = target(gallery, &self.cfg.pinned, widget);
                let mine = mine.filter(|_| !adds).map(|pin| pin.id.clone());
                let id = mine.unwrap_or_else(|| {
                    let mut pin = PinnedApp {
                        id: pins::new_id(),
                        kind: "widget".into(),
                        widget: Some(widget.into()),
                        ..Default::default()
                    };
                    wear(&mut pin, form);
                    let id = pin.id.clone();
                    self.change(|pins| pins.push(pin));
                    id
                });
                self.change(|pins| {
                    if let Some(pin) = pins::find_mut(pins, &id) {
                        wear(pin, form);
                    }
                });
                if let Some(gallery) = &mut self.desk.gallery {
                    gallery.pin = Some(id);
                    gallery.adds = false;
                }
                motion::clocked("worn");
            }
            Act::Close => return self.close_gallery(),
            _ => return,
        }
        self.show_gallery();
    }

    /// A press on the bar with it open: on a widget, it is the one that is
    /// changed; on its red button, it goes. False: it means what it always
    /// does.
    pub(super) fn picks_for_gallery(&mut self, at: usize, _held: Held) -> bool {
        if !self.gallery_open() {
            return false;
        }
        let id = self.shown.get(at).map(|shown| shown.tile.id.clone());
        let pin = id.and_then(|id| self.any_pin(&id));
        let Some(pin) = pin.filter(|pin| pin.kind == "widget") else {
            return false;
        };
        if self.on_badge(at) {
            self.remove(&pin.id, None);
            self.show_gallery();
            return true;
        }
        let theme = theme_of(&pin);
        if let Some(gallery) = &mut self.desk.gallery {
            gallery.theme = theme;
            gallery.pin = Some(pin.id);
            gallery.adds = false;
            gallery.query.clear();
        }
        self.show_gallery();
        true
    }

    /// The pointer is on the red button of this tile.
    fn on_badge(&self, at: usize) -> bool {
        let (Some([x, y]), Some(shown)) = (self.on_bar(), self.shown.get(at)) else {
            return false;
        };
        let (along, across) = if self.vertical() { (y, x) } else { (x, y) };
        let end = shown.place.at - self.scroll + shown.place.length;
        let side = self.layout.size * super::draw::BADGE;
        let first = (self.layout.depth - self.layout.size) / 2.0;
        // A little more than it is: it is small.
        let along = along > end - side - 4.0 && along < end + 6.0;
        along
            && if self.vertical() {
                across > first + self.layout.size - side - 4.0
            } else {
                across < first + side + 4.0
            }
    }
}
