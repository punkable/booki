//! The whole bar taken by the hand to another edge, or to another screen: where
//! it would be is shown while it is held, and it goes there when it is let go.
use super::desk::fail;
use super::panel::Panel;
use super::prefs::look::sample_of;
use super::prefs::Eyes;
use super::screen::Stage;
use super::sheet::{Cell, Look, Sheet};
use super::words::words;
use crate::dock_window::Display;
use crate::{config, native_text, win};

/// Where it would go.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Goes {
    edge: &'static str,
    /// The screen, as the settings keep it.
    index: i32,
    name: String,
}

/// The edge that is nearest to a point of a screen.
pub(super) fn nearest([x, y]: [i32; 2], [left, top, wide, tall]: [i32; 4]) -> &'static str {
    let all = [
        (top + tall - y, "bottom"),
        (y - top, "top"),
        (x - left, "left"),
        (left + wide - x, "right"),
    ];
    let near = all.into_iter().min_by_key(|(far, _)| *far);
    near.map_or("bottom", |(_, edge)| edge)
}

/// Where the bar would be there: as long and as thick as it is.
pub(super) fn place(edge: &str, area: [f32; 4], [long, thick]: [f32; 2], gap: f32) -> [f32; 4] {
    let [x, y, w, h] = area;
    let upright = matches!(edge, "left" | "right");
    let long = long.min(if upright { h } else { w } * 0.9);
    match edge {
        "left" => [x + gap, y + (h - long) / 2.0, thick, long],
        "right" => [x + w - thick - gap, y + (h - long) / 2.0, thick, long],
        "top" => [x + (w - long) / 2.0, y + gap, long, thick],
        _ => [x + (w - long) / 2.0, y + h - thick - gap, long, thick],
    }
}

impl Stage {
    /// While it is held.
    pub(super) fn carry_bar(&mut self) {
        let Some([x, y]) = super::acts::pointer_at() else {
            return;
        };
        let there = |one: &Display| {
            let [left, top] = one.at;
            x >= left && y >= top && x < left + one.size[0] as i32 && y < top + one.size[1] as i32
        };
        let all = win::displays::displays();
        let Some(index) = all.iter().position(there) else {
            return;
        };
        let screen = &all[index];
        let size = screen.size.map(|side| side as i32);
        let whole = [screen.at[0], screen.at[1], size[0], size[1]];
        let edge = nearest([x, y], whole);
        let goes = Goes {
            edge,
            index: index as i32,
            name: screen.name.clone(),
        };
        if self.goes.as_ref() == Some(&goes) {
            return;
        }
        self.goes = Some(goes);
        self.hint.hide();
        let area = win::work_area_ex(x, y, self.cfg.taskbar_follow);
        let area = area.unwrap_or((whole[0], whole[1], whole[2], whole[3]));
        let area = [area.0, area.1, area.2, area.3].map(|side| side as f32);
        let scale = screen.scale as f32;
        // The dock itself, as it would be there.
        let mut cfg = self.cfg.clone();
        cfg.edge = edge.into();
        let words = words(native_text::current());
        let tiles = super::tiles::tiles(&cfg, &self.around, self.said_at, words);
        let eyes = Eyes {
            world: &self.world,
            around: &self.around,
            now: self.said_at,
            mica: false,
        };
        let sample = sample_of(&cfg, tiles, &eyes);
        let bar = [sample.long * scale, sample.depth * scale];
        let gap = self.cfg.edge_gap as f32 * scale;
        let [left, top, wide, tall] = place(edge, area, bar, gap.max(6.0 * scale));
        let part = wide.max(tall) / bar[0].max(1.0);
        let size = if sample.upright() {
            [wide * part / scale, tall / scale]
        } else {
            [wide / scale, tall * part / scale]
        };
        let look = Look::Carried(sample, part);
        let cells = vec![Cell::new([0.0, 0.0, size[0], size[1]], look, "")];
        let sheet = Sheet {
            title: "Booki".into(),
            size,
            cells,
            ..Default::default()
        };
        if self.desk.ghost.is_none() {
            self.desk.ghost = Panel::new(&self.paint, true).ok();
        }
        if let (Some(ghost), Some(skin)) = (&mut self.desk.ghost, &self.skin) {
            ghost.calm = true;
            let shown = ghost.show(&self.paint, skin, sheet, [left, top], scale, false);
            if let Err(error) = shown {
                log::warn!("bar: where it goes was not shown: {error}");
            }
        }
        self.wake();
    }

    /// It is let go, there or nowhere.
    pub(super) fn put_bar(&mut self, stays: bool) {
        if let Some(mut ghost) = self.desk.ghost.take() {
            ghost.hide();
            ghost.destroy();
        }
        let Some(goes) = self.goes.take().filter(|_| !stays) else {
            return;
        };
        let other = self.on_screen_named(&goes.name);
        if goes.edge == self.cfg.edge && !other {
            return;
        }
        self.set_edge(goes.edge, other.then_some((goes.index, goes.name)));
    }

    /// Another edge, and maybe another screen, from now on.
    pub(super) fn set_edge(&mut self, edge: &str, screen: Option<(i32, String)>) {
        let saved = config::update(|cfg| {
            cfg.edge = edge.into();
            if let Some((index, name)) = screen {
                (cfg.monitor, cfg.monitor_name) = (index, name);
            }
            Ok(())
        });
        match saved {
            Ok(_) => drop(self.app.emit("booki://config-changed", ())),
            Err(_) => fail("status.saveError"),
        }
    }

    /// Whether that screen is another than the one the bar is on.
    fn on_screen_named(&self, name: &str) -> bool {
        let now = crate::dock_window::pick_monitor(&self.app);
        now.is_some_and(|now| now.name != name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_to_the_edge_that_is_nearest() {
        let screen = [100, 50, 1000, 600];
        assert_eq!(nearest([600, 640], screen), "bottom");
        assert_eq!(nearest([600, 60], screen), "top");
        assert_eq!(nearest([110, 300], screen), "left");
        assert_eq!(nearest([1090, 300], screen), "right");
    }

    #[test]
    fn it_is_shown_whole_in_the_middle_of_its_edge() {
        let area = [0.0, 0.0, 1000.0, 500.0];
        assert_eq!(
            place("bottom", area, [400.0, 60.0], 10.0),
            [300.0, 430.0, 400.0, 60.0]
        );
        assert_eq!(
            place("right", area, [400.0, 60.0], 10.0),
            [930.0, 50.0, 60.0, 400.0]
        );
        for edge in ["left", "right", "top", "bottom"] {
            let [x, y, w, h] = place(edge, area, [5000.0, 60.0], 10.0);
            assert!(
                x >= 0.0 && y >= 0.0 && x + w <= 1000.0 && y + h <= 500.0,
                "{edge}"
            );
        }
    }
}
