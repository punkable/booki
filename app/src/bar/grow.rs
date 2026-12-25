//! A panel that changes its size is one body that grows or shrinks: what is on
//! both sides goes to its new place, what is new comes up and what is over
//! fades. Here is where everything is at each moment; panel.rs paints it.
use super::body::{mix, spring};
use super::sheet::Cell;
use std::time::{Duration, Instant};

pub(crate) type Box4 = [f32; 4];

const GROWS: Duration = Duration::from_millis(340);
const OPENS: Duration = Duration::from_millis(280);
const LEAVES: Duration = Duration::from_millis(190);

fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
pub(crate) fn between(a: Box4, b: Box4, part: f32) -> Box4 {
    std::array::from_fn(|side| mix(a[side], b[side], part))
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

/// What a cell was on the other side, and where on the screen.
#[derive(Clone, Debug)]
pub(crate) struct Was {
    pub cell: Cell,
    pub at: Box4,
}

/// On its way from one size to another. Boxes are of the screen, in pixels.
#[derive(Clone, Debug)]
pub(crate) struct Grow {
    pub from: Box4,
    pub to: Box4,
    pub round: [f32; 2],
    /// What there was that is not there any more.
    pub gone: Vec<Was>,
    /// For each cell there is now, where it was; None for a new one.
    pub was: Vec<Option<Box4>>,
    pub leaves: bool,
    since: Instant,
    long: Duration,
}

/// How a cell is seen now: where, and how much.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Seen {
    pub at: Box4,
    pub much: f32,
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
                let at = had.iter().position(|old| same(&old.cell, &new.cell))?;
                Some(had.remove(at).at)
            })
            .collect();
        Self {
            from,
            to,
            round,
            gone: had,
            was,
            leaves: false,
            since: Instant::now(),
            long: if opens { OPENS } else { GROWS },
        }
    }

    /// Back to where it came from, or into something else.
    pub(crate) fn leaving(from: Box4, to: Box4, round: [f32; 2], had: Vec<Was>) -> Self {
        Self {
            leaves: true,
            long: LEAVES,
            ..Self::new((from, to), round, had, &[], false)
        }
    }

    fn time(&self) -> f32 {
        (self.since.elapsed().as_secs_f32() / self.long.as_secs_f32()).min(1.0)
    }
    pub(crate) fn done(&self) -> bool {
        self.since.elapsed() >= self.long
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
            Some(was) => Seen {
                at: between(was, to, spring(time)),
                much: 1.0,
            },
            // The body makes room first.
            None => Seen {
                at: to,
                much: smooth((time - 0.12) / 0.5),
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
                let at = had.iter().position(|(_, old)| same(old, new))?;
                was.get(had.remove(at).0).copied().flatten()
            })
            .collect();
    }
    /// How much is still seen of what goes.
    pub(crate) fn over(&self) -> f32 {
        1.0 - smooth(self.time() / if self.leaves { 0.55 } else { 0.32 })
    }
    /// How much of the body itself is seen: it comes in at once, and goes when
    /// it is small already.
    pub(crate) fn there(&self, opens: bool) -> f32 {
        match (self.leaves, opens) {
            (true, _) => 1.0 - smooth((self.time() - 0.6) / 0.4),
            (_, true) => smooth(self.time() / 0.18),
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
