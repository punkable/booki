//! A panel that changes its size is one body that grows or shrinks: what is on
//! both sides goes to its new place, what is new comes up and what is over
//! fades. Here is where everything is at each moment; panel.rs paints it.
use super::body::{mix, spring};
use super::sheet::Cell;

pub(crate) type Box4 = [f32; 4];

/// How long each takes, in seconds.
const GROWS: f32 = 0.34;
const LEAVES: f32 = 0.2;
/// However long a picture took to be painted, it goes no further at once: on a
/// slow PC it takes a little more, and does not jump.
const STEP: f32 = 0.034;

fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
pub(crate) fn between(a: Box4, b: Box4, part: f32) -> Box4 {
    std::array::from_fn(|side| mix(a[side], b[side], part))
}
/// Where a thing of a body is when that body has another size: what is by an
/// edge stays by it, and what is in the middle, in the middle.
fn follows(at: Box4, of: Box4, body: Box4) -> Box4 {
    let side = |low: usize| {
        let free = of[low + 2] - at[low + 2];
        let part = match free > 1.0 {
            true => ((at[low] - of[low]) / free).clamp(0.0, 1.0),
            false => 0.5,
        };
        let ends = [
            body[low] - of[low],
            body[low] + body[low + 2] - of[low] - of[low + 2],
        ];
        at[low] + mix(ends[0], ends[1], part)
    };
    [side(0), side(1), at[2], at[3]]
}
/// The smallest box with both in it.
pub(crate) fn union(a: Box4, b: Box4) -> Box4 {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    let (right, low) = (
        (a[0] + a[2]).max(b[0] + b[2]),
        (a[1] + a[3]).max(b[1] + b[3]),
    );
    [x, y, right - x, low - y]
}
/// A panel that opens or is shut is one picture, with all that is in it, at
/// its own size: it rises a little from the side the dock is on and is seen.
/// Letters that grow are never sharp, and nobody waits for them. How long it
/// takes to come and to go, and how far it rises, in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pace {
    pub comes: f32,
    pub goes: f32,
    pub rises: f32,
}
/// There at once, only not from one picture of the screen to the next.
pub(crate) const SWIFT: Pace = Pace {
    comes: 0.11,
    goes: 0.08,
    rises: 5.0,
};
pub(crate) const FLUID: Pace = Pace {
    comes: 0.2,
    goes: 0.13,
    rises: 14.0,
};
pub(crate) fn pace(simple: bool) -> Pace {
    if simple {
        SWIFT
    } else {
        FLUID
    }
}

/// How far from its place it is (1: all it rises) and how much of it is seen,
/// this part of its time after it was `from`.
pub(crate) fn fold(opens: bool, from: [f32; 2], time: f32) -> [f32; 2] {
    let time = time.clamp(0.0, 1.0);
    match opens {
        true => [
            mix(from[0], 0.0, 1.0 - (1.0 - time).powi(3)),
            mix(from[1], 1.0, smooth(time / 0.7)),
        ],
        false => [
            mix(from[0], 0.6, time * time),
            mix(from[1], 0.0, smooth(time)),
        ],
    }
}

/// The same thing, on one side and on the other.
fn same(a: &Cell, b: &Cell) -> bool {
    let alike = std::mem::discriminant(&a.look) == std::mem::discriminant(&b.look);
    let called = !a.name.is_empty() || !a.id.is_empty() || a.act.is_some();
    let field = a.writes() && b.writes();
    field || (alike && called && a.name == b.name && a.id == b.id && a.act == b.act)
}

/// A figure that goes on: the time that is left, before and after a second.
fn counts(a: &Cell, b: &Cell) -> bool {
    let figure = |cell: &Cell| {
        let some = cell.name.chars().any(|one| one.is_ascii_digit());
        let only = |one: char| one.is_ascii_digit() || ":.% ".contains(one);
        some && cell.act.is_none() && cell.name.chars().all(only)
    };
    let alike = std::mem::discriminant(&a.look) == std::mem::discriminant(&b.look);
    alike && figure(a) && figure(b)
}
/// Both sheets say the same, but for a figure that went on.
pub(crate) fn alike(a: &[Cell], b: &[Cell]) -> bool {
    let one = |(a, b): (&Cell, &Cell)| {
        (a.name == b.name && a.id == b.id && a.act == b.act) || counts(a, b)
    };
    a.len() == b.len() && a.iter().zip(b).all(one)
}
/// How large its letters are, beside those of the other.
fn letters(cell: &Cell) -> Option<f32> {
    match cell.look {
        super::sheet::Look::Words { size, .. } => Some(size),
        _ => None,
    }
}

/// What a cell was on the other side, and where on the screen.
#[derive(Clone, Debug)]
pub(crate) struct Was {
    pub cell: Cell,
    pub at: Box4,
    /// How much of it was seen: it may have been on its way.
    pub much: f32,
}

/// On its way from one size to another. Boxes are of the screen, in pixels.
#[derive(Clone, Debug)]
pub(crate) struct Grow {
    pub from: Box4,
    pub to: Box4,
    pub round: [f32; 2],
    /// What there was that is not there any more.
    pub gone: Vec<Was>,
    /// For each cell there is now, where it was, how large its letters were
    /// and how much was seen of it; None for a new one.
    pub was: Vec<Option<(Box4, f32, f32)>>,
    pub leaves: bool,
    /// It melts into another body, that is there already.
    pub melts: bool,
    /// Seconds of it that were seen, and all it takes.
    lived: f32,
    long: f32,
}

/// How a cell is seen now: where, and how much.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Seen {
    pub at: Box4,
    pub much: f32,
    /// Its letters grow with it: how large they are now.
    pub size: f32,
}

impl Grow {
    /// `had`: what is seen now. `has`: what will be, each at its place.
    pub(crate) fn new(
        (from, to): (Box4, Box4),
        round: [f32; 2],
        mut had: Vec<Was>,
        has: &[Was],
    ) -> Self {
        let was = has
            .iter()
            .map(|new| {
                let at = had.iter().position(|old| same(&old.cell, &new.cell));
                let near = || had.iter().position(|old| counts(&old.cell, &new.cell));
                let old = had.remove(at.or_else(near)?);
                let size = letters(&old.cell).zip(letters(&new.cell));
                let size = size.map_or(1.0, |(old, new)| old / new);
                Some((old.at, size, old.much))
            })
            .collect();
        Self {
            from,
            to,
            round,
            gone: had,
            was,
            leaves: false,
            melts: false,
            lived: 0.0,
            long: GROWS,
        }
    }

    /// Back to where it came from, or into something else.
    pub(crate) fn leaving(
        (from, to): (Box4, Box4),
        round: [f32; 2],
        had: Vec<Was>,
        has: &[Was],
    ) -> Self {
        Self {
            leaves: true,
            long: LEAVES,
            ..Self::new((from, to), round, had, has)
        }
    }

    fn time(&self) -> f32 {
        (self.lived / self.long).min(1.0)
    }
    /// Another picture of it is painted.
    pub(crate) fn lives(&mut self, dt: f32) {
        self.lived += dt.min(STEP);
    }
    pub(crate) fn done(&self) -> bool {
        self.lived >= self.long
    }
    /// All that it goes through.
    pub(crate) fn room(&self) -> Box4 {
        union(self.from, self.to).map(f32::round)
    }
    pub(crate) fn body(&self) -> (Box4, f32) {
        self.body_at(self.time())
    }
    fn body_at(&self, time: f32) -> (Box4, f32) {
        let part = spring(time);
        (
            between(self.from, self.to, part),
            mix(self.round[0], self.round[1], part),
        )
    }
    /// A cell that there is now, that will be at that place.
    pub(crate) fn cell(&self, nth: usize, to: Box4) -> Seen {
        self.cell_at(nth, to, self.time())
    }
    fn cell_at(&self, nth: usize, to: Box4, time: f32) -> Seen {
        match self.was.get(nth).copied().flatten() {
            Some((was, size, much)) => Seen {
                at: between(was, to, spring(time)),
                much: mix(much, 1.0, smooth(time / 0.62)),
                size: mix(size, 1.0, spring(time)),
            },
            // The body makes room first, and it goes with its edges.
            None => Seen {
                at: follows(to, self.to, self.body_at(time).0),
                much: smooth((time - 0.04) / 0.4),
                size: 1.0,
            },
        }
    }
    /// How much is seen of what is new.
    pub(crate) fn comes(&self) -> f32 {
        self.cell_at(usize::MAX, [0.0; 4], self.time()).much
    }
    /// It goes to the same place, but what is in it is not the same.
    pub(crate) fn again(&mut self, old: &[Cell], new: &[Cell]) {
        let mut had: Vec<(usize, &Cell)> = old.iter().enumerate().collect();
        let was = std::mem::take(&mut self.was);
        self.was = new
            .iter()
            .map(|new| {
                let at = had.iter().position(|(_, old)| same(old, new));
                let near = || had.iter().position(|(_, old)| counts(old, new));
                let at = at.or_else(near)?;
                was.get(had.remove(at).0).copied().flatten()
            })
            .collect();
    }
    /// Where what goes is now: inside, as the body closes on it.
    pub(crate) fn going(&self, was: &Was) -> Box4 {
        follows(was.at, self.from, self.body().0)
    }
    /// How much is still seen of what goes.
    pub(crate) fn over(&self) -> f32 {
        1.0 - smooth(self.time() / if self.leaves { 0.7 } else { 0.4 })
    }
    /// How much of the body itself is seen: it goes when it is small already.
    pub(crate) fn there(&self) -> f32 {
        if self.melts {
            return 1.0 - smooth(self.time() / 0.3);
        }
        match self.leaves {
            true => 1.0 - smooth((self.time() - 0.7) / 0.3),
            false => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sheet::Look;
    use super::*;

    fn cell(name: &str, at: Box4) -> Was {
        Was {
            cell: Cell::new(at, Look::Head, name),
            at,
            much: 1.0,
        }
    }

    #[test]
    fn what_is_on_both_sides_goes_to_its_place_and_the_rest_fades() {
        let (from, to) = ([100.0, 200.0, 80.0, 24.0], [40.0, 150.0, 200.0, 74.0]);
        let had = vec![
            cell("15:13", [120.0, 204.0, 40.0, 16.0]),
            cell("old", [0.0; 4]),
        ];
        let time = [60.0, 160.0, 50.0, 20.0];
        let has = [
            cell("15:13", time),
            cell("Focus", [180.0, 160.0, 40.0, 16.0]),
        ];
        let grow = Grow::new((from, to), [12.0, 24.0], had, &has);
        assert_eq!((grow.gone.len(), grow.was[1]), (1, None));
        assert_eq!(grow.body_at(0.0), (from, 12.0));
        let (end, round) = grow.body_at(1.0);
        assert!(end.iter().zip(to).all(|(a, b)| (a - b).abs() < 0.01) && round > 23.9);
        let begins = grow.cell_at(0, time, 0.0);
        assert_eq!((begins.at, begins.much), ([120.0, 204.0, 40.0, 16.0], 1.0));
        assert_eq!(grow.cell_at(1, has[1].at, 0.0).much, 0.0);
        assert_eq!(grow.cell_at(1, has[1].at, 0.9).much, 1.0);
        assert_eq!(grow.room(), [40.0, 150.0, 200.0, 74.0]);
    }

    #[test]
    fn what_is_by_an_edge_stays_by_it_and_a_figure_goes_on() {
        let (from, to) = ([100.0, 100.0, 100.0, 40.0], [0.0, 60.0, 300.0, 80.0]);
        let right = [260.0, 70.0, 30.0, 16.0];
        assert_eq!(follows(right, to, to), right);
        let [x, _, w, _] = follows(right, to, from);
        assert!(x > 160.0 && x + w <= 200.0, "{x}");
        let words = |size: f32, name: &str, at: Box4| Was {
            cell: Cell::new(
                at,
                Look::Words {
                    size,
                    bold: true,
                    quiet: false,
                    middle: false,
                },
                name,
            ),
            at,
            much: 1.0,
        };
        let had = vec![words(12.0, "15:22", [140.0, 110.0, 30.0, 16.0])];
        let has = [words(24.0, "15:21", [10.0, 70.0, 80.0, 30.0])];
        let grow = Grow::new((from, to), [8.0; 2], had, &has);
        assert!(
            grow.gone.is_empty(),
            "a second went by, it is the same clock"
        );
        assert_eq!(grow.cell_at(0, has[0].at, 0.0).size, 0.5);
        assert_eq!(grow.cell_at(0, has[0].at, 1.0).size, 1.0);
    }

    #[test]
    fn the_same_card_is_known_when_a_second_goes_by() {
        let of = |names: [&str; 2]| names.map(|name| cell(name, [0.0; 4]).cell);
        assert!(alike(&of(["14:30", "Focus"]), &of(["14:29", "Focus"])));
        assert!(!alike(&of(["Open", "Mail"]), &of(["Open", "Code"])));
        assert!(!alike(&of(["Open", "Mail"]), &of(["Open", "Mail"])[..1]));
    }

    #[test]
    fn what_was_hardly_seen_goes_on_from_there() {
        let (from, to) = ([100.0, 100.0, 100.0, 40.0], [0.0, 60.0, 300.0, 80.0]);
        let mut half = cell("Good morning", from);
        half.much = 0.25;
        let has = [cell("Good morning", to)];
        let grow = Grow::new((from, to), [8.0; 2], vec![half], &has);
        assert_eq!(grow.cell_at(0, to, 0.0).much, 0.25);
        assert_eq!(grow.cell_at(0, to, 1.0).much, 1.0);
    }

    #[test]
    fn it_never_leaves_its_room_nor_goes_back() {
        let (from, to) = ([10.0, 90.0, 300.0, 40.0], [60.0, 20.0, 180.0, 110.0]);
        let grow = Grow::new((from, to), [8.0; 2], Vec::new(), &[]);
        let [x, y, w, h] = grow.room();
        let mut before = from;
        for step in 0..=60 {
            let (at, _) = grow.body_at(step as f32 / 60.0);
            assert!(at[0] >= x - 0.6 && at[1] >= y - 0.6, "{at:?}");
            assert!(at[0] + at[2] <= x + w + 0.6 && at[1] + at[3] <= y + h + 0.6);
            for side in 0..4 {
                let way = (to[side] - from[side]).signum();
                assert!((at[side] - before[side]) * way >= -0.001);
            }
            before = at;
        }
    }

    #[test]
    fn a_panel_comes_and_goes_with_no_jump_and_is_quick() {
        for pace in [SWIFT, FLUID] {
            assert!(pace.comes <= 0.2 && pace.goes < pace.comes);
            for (opens, from) in [
                (true, [1.0, 0.0]),
                (true, [0.3, 0.6]),
                (false, [0.0, 1.0]),
                (false, [0.4, 0.5]),
            ] {
                let at = |nth: usize| fold(opens, from, nth as f32 / 24.0);
                assert_eq!(at(0), from, "it goes on from where it was");
                assert_eq!(at(24)[1], if opens { 1.0 } else { 0.0 });
                if opens {
                    assert_eq!(at(24)[0], 0.0, "in its place");
                }
                for nth in 0..24 {
                    let (a, b) = (at(nth), at(nth + 1));
                    assert!((b[1] >= a[1]) == opens || a[1] == b[1], "one way only");
                    assert!((a[1] - b[1]).abs() < 0.12, "{opens} {nth}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn from_one_panel_to_another_it_is_never_an_empty_box() {
        let (from, to) = ([100.0, 100.0, 100.0, 40.0], [0.0, 60.0, 300.0, 80.0]);
        let had = vec![cell("old", from)];
        let mut grow = Grow::new((from, to), [8.0; 2], had, &[cell("new", to)]);
        while !grow.done() {
            let seen = grow.over().max(grow.comes());
            assert!(seen > 0.35, "{seen}");
            grow.lives(1.0 / 60.0);
        }
    }
}
