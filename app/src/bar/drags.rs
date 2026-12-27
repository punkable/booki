//! A tile in the hand: moved along the bar, put on another one, taken off; or
//! the bar itself on its way to another edge.
use super::acts::{pointer_at, Sizes};
use super::cards::{cells, pulled};
use super::notes::Button;
use super::rearrange;
use super::reorder::{aim, Aim, Other};
use super::screen::Stage;
use super::sheet::Act;
use super::tiles::Face;
use super::words::words;
use crate::config;
use crate::native_text;
use crate::win;
use std::time::{Duration, Instant};

const LONG_PRESS: Duration = Duration::from_millis(550);
/// Holding one tile over another makes a group after this.
const GROUPS: Duration = Duration::from_millis(160);

/// A tile that is being moved.
pub(super) struct Drag {
    /// Where it was taken, from its corner.
    pub grab: [f32; 2],
    pub at: [f32; 2],
    pub armed: Option<(String, Instant)>,
    pub groups: bool,
    /// Letting go takes it off.
    pub leaves: bool,
    /// It is off the bar, but not yet enough to be taken off.
    pub away: bool,
    /// Since when it is far enough for that.
    pub left: Option<Instant>,
}

/// How much of the icon is seen in the hand. Far from the bar its picture goes
/// on in the name, by the pointer, and the icon would be cut where the window
/// of the bar ends: it fades as the name comes, some pictures later, so that
/// one of the two is always there.
fn seen(left: Option<Duration>) -> f32 {
    let after = left.map_or(0.0, |left| (left.as_secs_f32() - 0.05) / 0.06);
    0.92 * (1.0 - after.clamp(0.0, 1.0))
}

impl Stage {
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
            if win::platform::escape_is_down() {
                self.press = None;
                self.hands.let_go();
                return self.put_bar(true);
            }
            return self.carry_bar();
        }
        if let Some(sizes) = press.sizes {
            return self.pull_end(sizes);
        }
        if press.slides {
            let from = press.from;
            if !super::hands::pressed() {
                // It was let go, and somebody else heard it.
                self.press = None;
                return self.end_slide();
            }
            self.wake();
            // Along the dock it is the group itself that is moved.
            let [along, across] = self.along([at[0] - from[0], at[1] - from[1]]);
            let (along, across) = ((along - self.scroll).abs(), across.abs());
            let on_bar = self.pulled(at) <= 0.0;
            // A hand on its way to the list goes aside a little too.
            if !(on_bar && along > 14.0 && along > across * 2.5) {
                if let Some(fly) = &mut self.desk.fly {
                    fly.under();
                }
                return;
            }
            self.close_flyout();
            if let Some(press) = &mut self.press {
                press.slides = false;
            }
            return;
        }
        let Some(id) = press.id.clone().filter(|_| !press.beside) else {
            // The bar itself: it goes to another edge.
            if moved > 20.0 && self.cfg.takes("dragBar") {
                if let Some(press) = &mut self.press {
                    press.edge = true;
                }
                self.close_panels();
                self.carry_bar();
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
                // For a finger, which has no right button.
                self.menu(Some(tile), false);
            }
            return;
        }
        // A hand takes it from the Assistant's: the rest go on to their places.
        let from = press.from;
        self.end_spell();
        let place = self.shown[tile].place;
        let [along, across] = self.along(from);
        let grab = [along - place.at, across - self.layout.pad[1]];
        if let Some(press) = &mut self.press {
            press.drag = Some(Drag {
                grab,
                at,
                armed: None,
                groups: false,
                leaves: false,
                away: false,
                left: None,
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

    /// The end of a widget goes with the hand: each length it can have, seen
    /// as soon as it is reached. Escape leaves it as it was.
    fn pull_end(&mut self, sizes: Sizes) {
        let id = self.press.as_ref().and_then(|press| press.id.clone());
        let (Some(id), Some([x, _])) = (id, pointer_at()) else {
            return;
        };
        let step = self.layout.size + self.cfg.spacing as f32;
        let by = (x - sizes.from) as f32 / self.scale.max(0.1);
        let stops = win::platform::escape_is_down();
        let wanted = if stops {
            sizes.was
        } else {
            pulled(sizes.was, by, step)
        };
        let pin = self.cfg.pinned.iter().find(|pin| pin.id == id);
        if pin.is_some_and(|pin| cells(pin) != wanted) {
            if let Some(sizes) = self.press.as_mut().and_then(|press| press.sizes.as_mut()) {
                sizes.moved = true;
            }
            self.change(|pins| {
                super::pins::style(pins, &id, "span", serde_json::json!(wanted));
            });
        }
        if stops {
            self.press = None;
            self.hands.let_go();
            self.see_busy();
            self.see_end();
        }
    }

    pub(super) fn dragged(&self) -> Option<(usize, &Drag)> {
        let press = self.press.as_ref()?;
        let drag = press.drag.as_ref()?;
        let id = press.id.as_deref()?;
        let at = self.shown.iter().position(|shown| shown.tile.id == id)?;
        Some((at, drag))
    }

    /// How far a point is from the bar, towards the middle of the screen.
    pub(super) fn pulled(&self, [x, y]: [f32; 2]) -> f32 {
        let depth = self.layout.depth;
        match self.cfg.edge.as_str() {
            "top" => y - depth,
            "left" => x - depth,
            "right" => -x,
            _ => -y,
        }
    }

    pub(super) fn drag(&mut self, at: [f32; 2]) {
        let Some((moved, _)) = self.dragged() else {
            return;
        };
        let words = words(native_text::current());
        let far = self.pulled(at);
        let leaves = far > 44.0 && self.cfg.takes("dragOut");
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
        if far <= 30.0 {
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
            drag.left = leaves.then(|| drag.left.unwrap_or_else(Instant::now));
            let much = seen(drag.left.map(|left| left.elapsed()));
            let _ = self.shown[moved].visual.SetOpacity(much);
        }
        match hint {
            _ if leaves => {
                let of = super::tiles::pictures_of(&self.shown[moved].tile);
                let picture = of.first().and_then(|picture| self.pictures.get(picture));
                self.show_name_at_pointer(words.get("m.remove"), picture.as_deref());
            }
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
    pub(super) fn move_tile(&mut self, from: usize, to: usize) {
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

    pub(super) fn drop_tile(&mut self, id: String, drag: Drag) {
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
            // It went from the hand: it is not seen back in its place.
            if let Some(shown) = self.shown.iter().find(|shown| shown.tile.id == id) {
                let _ = shown.visual.SetOpacity(0.0);
            }
            self.flung = Some(id.clone());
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
                let saved = config::update_soon(|cfg| {
                    rearrange(&mut cfg.pinned, &order);
                    Ok(())
                });
                match saved {
                    Ok(()) => crate::bar::look_again(),
                    Err(error) => log::warn!("bar: the new order was not saved: {error}"),
                }
            }
            self.put_back();
        }
    }

    /// Everything where the settings say.
    pub(super) fn put_back(&mut self) {
        for shown in &self.shown {
            let _ = shown.visual.SetOpacity(1.0);
        }
        self.light(None);
        self.hint.hide();
        self.refresh();
        self.wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_there_until_its_name_is() {
        let after = |ms| seen(Some(Duration::from_millis(ms)));
        assert_eq!(seen(None), 0.92);
        assert_eq!(after(0), 0.92);
        assert_eq!(after(50), 0.92);
        assert!(after(80) > 0.0 && after(80) < 0.92);
        assert_eq!(after(200), 0.0);
    }
}
