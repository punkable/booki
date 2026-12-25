//! A panel that changes its size is one body that grows or shrinks: what is on
//! both sides goes to its new place, what is new comes up and what is over
//! fades. Here is where everything is at each moment; panel.rs paints it.
use super::body::{mix, spring};
use super::sheet::Cell;

pub(crate) type Box4 = [f32; 4];

/// How long each takes, in seconds.
const GROWS: f32 = 0.34;
const OPENS: f32 = 0.28;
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
/// Where a body comes from when it opens: near what it was called from, and a
/// part of its size.
pub(crate) fn seed(to: Box4, [ox, oy]: [f32; 2]) -> Box4 {
    const PART: [f32; 2] = [0.62, 0.38];
    let [x, y, w, h] = to;
    let (ox, oy) = (ox.clamp(x, x + w), oy.clamp(y, y + h));
    [
        ox + (x - ox) * PART[0],
        oy + (y - oy) * PART[1],
        w * PART[0],
        h * PART[1],
    ]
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
        opens: bool,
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
            long: if opens { OPENS } else { GROWS },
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
            ..Self::new((from, to), round, had, has, false)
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
                much: smooth((time - 0.12) / 0.5),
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
        1.0 - smooth(self.time() / if self.leaves { 0.55 } else { 0.32 })
    }
    /// How much of the body itself is seen: it comes in at once, and goes when
    /// it is small already.
    pub(crate) fn there(&self, opens: bool) -> f32 {
        if self.melts {
            return 1.0 - smooth(self.time() / 0.3);
        }
        match (self.leaves, opens) {
            (true, _) => 1.0 - smooth((self.time() - 0.82) / 0.18),
            (_, true) => smooth(self.time() / 0.12),
            _ => 1.0,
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
        let grow = Grow::new((from, to), [12.0, 24.0], had, &has, false);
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
        let grow = Grow::new((from, to), [8.0; 2], had, &has, false);
        assert!(
            grow.gone.is_empty(),
            "a second went by, it is the same clock"
        );
        assert_eq!(grow.cell_at(0, has[0].at, 0.0).size, 0.5);
        assert_eq!(grow.cell_at(0, has[0].at, 1.0).size, 1.0);
    }

    #[test]
    fn what_was_hardly_seen_goes_on_from_there() {
        let (from, to) = ([100.0, 100.0, 100.0, 40.0], [0.0, 60.0, 300.0, 80.0]);
        let mut half = cell("Good morning", from);
        half.much = 0.25;
        let has = [cell("Good morning", to)];
        let grow = Grow::new((from, to), [8.0; 2], vec![half], &has, false);
        assert_eq!(grow.cell_at(0, to, 0.0).much, 0.25);
        assert_eq!(grow.cell_at(0, to, 1.0).much, 1.0);
    }

    #[test]
    fn it_never_leaves_its_room_nor_goes_back() {
        let (from, to) = ([10.0, 90.0, 300.0, 40.0], [60.0, 20.0, 180.0, 110.0]);
        let grow = Grow::new((from, to), [8.0; 2], Vec::new(), &[], true);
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
    fn it_opens_from_where_it_was_called() {
        let to = [100.0, 100.0, 300.0, 400.0];
        let [x, y, w, h] = seed(to, [250.0, 900.0]);
        assert_eq!(y + h, 500.0, "its foot is on the bar's side");
        assert_eq!(x + w / 2.0, 250.0);
        assert_eq!(seed(to, [0.0, 0.0])[..2], [100.0, 100.0], "from its corner");
    }
}
