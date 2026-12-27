//! Going from one page to another of the same thing: into a folder and back, to
//! the next month, to another page of Settings. What it stands on stays where
//! it is, and what it says goes the way one goes: what is further in comes from
//! the right, the way back from the left, and what is under it in a list from
//! below. panel.rs paints it on its way.
use super::motion;
use super::sheet::{Cell, Look, Sheet};
use std::time::{Duration, Instant};

/// Which page of what thing a sheet is.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Place {
    /// The thing: a folder of the dock, a menu, Settings. Empty: it has no
    /// other pages.
    pub of: String,
    /// How far in it is.
    pub deep: i32,
    /// Which one it is in a list that is seen: its pages are over and under
    /// each other.
    pub line: i32,
}

impl Place {
    pub(crate) fn new(of: impl Into<String>, deep: i32) -> Self {
        Self {
            of: of.into(),
            deep,
            line: 0,
        }
    }
    /// Another page of the same thing, or the same one.
    pub(crate) fn alike(&self, next: &Self) -> bool {
        !self.of.is_empty() && self.of == next.of
    }
    /// Where the next one comes from: 1 is the right, or below.
    pub(crate) fn way(&self, next: &Self) -> Option<[f32; 2]> {
        if !self.alike(next) {
            return None;
        }
        let sign = |a: i32, b: i32| (b - a).signum() as f32;
        // Another part of the list, however deep one was in this one.
        match (sign(self.line, next.line), sign(self.deep, next.deep)) {
            (0.0, 0.0) => None,
            (0.0, deep) => Some([deep, 0.0]),
            (line, _) => Some([0.0, line]),
        }
    }
}

/// How long it takes, and how far what comes begins, in units.
pub(crate) const WALKS: Duration = Duration::from_millis(230);
const FAR: [f32; 2] = [44.0, 26.0];

/// What there was, while it goes.
pub(crate) struct Walk {
    pub old: Sheet,
    pub scroll: f32,
    way: [f32; 2],
    /// None until it is painted for the first time.
    since: Option<Instant>,
    /// What is the same in both, and does not move: of the new and of the old.
    pub stays: [Vec<bool>; 2],
}

/// How far from its place, and how much of it is seen.
pub(crate) type Seen = ([f32; 2], f32);

impl Walk {
    pub(crate) fn new(old: Sheet, scroll: f32, new: &Sheet, way: [f32; 2]) -> Self {
        let stays = same(&old.cells, &new.cells, scroll == 0.0);
        Self {
            old,
            scroll,
            way,
            since: None,
            stays,
        }
    }
    /// The page one goes to says something else already.
    pub(crate) fn goes_to(&mut self, new: &Sheet) {
        self.stays = same(&self.old.cells, &new.cells, self.scroll == 0.0);
    }
    /// It sets off with its first picture.
    pub(crate) fn begins(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }
    pub(crate) fn over(&self, now: Instant) -> bool {
        self.since
            .is_some_and(|since| now.saturating_duration_since(since) >= WALKS)
    }
    /// What goes and what comes, now.
    pub(crate) fn now(&self, now: Instant) -> [Seen; 2] {
        let gone = self
            .since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        steps(self.way, gone.as_secs_f32() / WALKS.as_secs_f32())
    }
}

/// What goes is out of the way at once, a little towards where one came from;
/// what comes is seen from the first moments, and arrives softly.
fn steps(way: [f32; 2], time: f32) -> [Seen; 2] {
    let time = time.clamp(0.0, 1.0);
    let far = motion::spring(time);
    let at = |part: f32| [way[0] * FAR[0] * part, way[1] * FAR[1] * part];
    // One after the other: two texts in the same place are not read.
    let goes = (at(-0.6 * far), 1.0 - motion::smooth(time / 0.19));
    let comes = (at(1.0 - far), motion::smooth((time - 0.11) / 0.36));
    [goes, comes]
}

/// What is always there and is the same thing in the same place: a tool, a name
/// of a list at the side. It does not go anywhere because the rest does. Of what
/// scrolls, only what is the very same, when both pages are at their beginning.
fn same(old: &[Cell], new: &[Cell], begins: bool) -> [Vec<bool>; 2] {
    let mut stays = [vec![false; new.len()], vec![false; old.len()]];
    for (nth, cell) in new.iter().enumerate() {
        if !cell.fixed && !begins {
            continue;
        }
        let is = |was: &Cell| {
            if !cell.fixed {
                return was == cell;
            }
            let near = was.at.iter().zip(cell.at).all(|(a, b)| (a - b).abs() < 1.0);
            let kind = std::mem::discriminant(&was.look) == std::mem::discriminant(&cell.look);
            let does = cell.act.is_some() && was.act.is_some();
            let face = matches!(cell.look, Look::Face(..)) && was.look != cell.look;
            was.fixed && near && kind && !face && (was.name == cell.name || does)
        };
        let there = old
            .iter()
            .enumerate()
            .position(|(at, was)| !stays[1][at] && is(was));
        if let Some(at) = there {
            (stays[0][nth], stays[1][at]) = (true, true);
        }
    }
    stays
}

#[cfg(test)]
mod tests {
    use super::super::sheet::Act;
    use super::*;

    #[test]
    fn one_goes_in_to_the_right_and_comes_back_from_the_left() {
        let at = |deep, line| Place {
            of: "a".into(),
            deep,
            line,
        };
        assert_eq!(at(0, 0).way(&at(1, 0)), Some([1.0, 0.0]));
        assert_eq!(at(3, 0).way(&at(1, 0)), Some([-1.0, 0.0]));
        assert_eq!(
            at(2, 1).way(&at(0, 4)),
            Some([0.0, 1.0]),
            "another of the list"
        );
        assert_eq!(at(0, 4).way(&at(0, 1)), Some([0.0, -1.0]));
        assert_eq!(at(1, 1).way(&at(1, 1)), None, "the same page");
        let other = Place::new("b", 1);
        assert_eq!(at(0, 0).way(&other), None, "another thing");
        let none = Place::default();
        assert_eq!(none.way(&Place::new("", 1)), None);
    }

    #[test]
    fn what_goes_is_away_before_what_comes_is_whole_and_nothing_jumps() {
        let way = [1.0, 0.0];
        let [goes, comes] = steps(way, 0.0);
        assert_eq!((goes, comes.1), (([0.0, 0.0], 1.0), 0.0));
        let [goes, comes] = steps(way, 1.0);
        assert_eq!((goes.1, comes), (0.0, ([0.0, 0.0], 1.0)));
        let mut last = steps(way, 0.0);
        for step in 1..=100 {
            let now = steps(way, step as f32 / 100.0);
            assert!(
                now[0].1 + now[1].1 < 1.02 && now[0].1.min(now[1].1) < 0.12,
                "both are read at once at {step}"
            );
            assert!(now[0].1 + now[1].1 > 0.08, "there is nothing at {step}");
            assert!(now[1].0[0] <= last[1].0[0] && now[0].0[0] <= last[0].0[0]);
            assert!((now[1].0[0] - last[1].0[0]).abs() < 4.0);
            last = now;
        }
    }

    #[test]
    fn the_tools_stay_and_what_is_read_goes() {
        let tool = |x: f32, name: &str| {
            let cell = Cell::new([x, 0.0, 30.0, 30.0], Look::Icon("x"), name);
            cell.does(Act::Close).stays()
        };
        let says = |name: &str| Cell::new([0.0, 0.0, 90.0, 20.0], Look::Head, name).stays();
        let file = |name: &str| Cell::new([0.0, 60.0, 90.0, 20.0], Look::Head, name);
        let old = [says("One"), tool(100.0, "Close"), file("a"), file("b")];
        let new = [
            tool(100.0, "Close"),
            says("Two"),
            file("c"),
            tool(10.0, "Back"),
            file("b"),
        ];
        let [comes, goes] = same(&old, &new, true);
        assert_eq!(comes, [true, false, false, false, true]);
        assert_eq!(goes, [false, true, false, true]);
        let [comes, _] = same(&old, &new, false);
        assert!(!comes[4], "it was further down");
    }
}
