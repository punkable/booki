//! A switch that is turned and a choice that is changed are seen to go from
//! what they were to what they are: here is what has changed between a sheet
//! and the next one; panel.rs paints it on its way.
use super::sheet::{Box4, Cell, Look};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Turn {
    /// This one went on or off.
    Switch(usize),
    /// Of the choices on this tray another one is chosen, this cell: where the
    /// last one was, from the corner of the tray.
    Slides {
        tray: usize,
        chosen: usize,
        from: Box4,
    },
}

fn is_switch(cell: &Cell) -> bool {
    matches!(cell.look, Look::Switch | Look::Toggle(_))
}
fn beside(a: Box4, b: Box4) -> bool {
    (a[0] - b[0]).abs() < 1.0 && (a[2] - b[2]).abs() < 1.0
}

/// The choices on a tray: which cells they are, and the one that is chosen.
fn choices(cells: &[Cell], tray: usize) -> (Vec<&str>, Option<usize>) {
    let [x, y, w, h] = cells[tray].at;
    let on_it = |cell: &Cell| {
        let [cx, cy, ..] = cell.at;
        cell.look == Look::Segment && cx >= x && cx < x + w && cy >= y && cy < y + h
    };
    let all = cells.iter().enumerate().filter(|(_, cell)| on_it(cell));
    let mut names = Vec::new();
    let mut chosen = None;
    for (at, cell) in all {
        names.push(cell.name.as_str());
        if cell.on == Some(true) {
            chosen = Some(at);
        }
    }
    (names, chosen)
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
/// What was turned from one to the other.
pub(crate) fn turns(old: &[Cell], new: &[Cell]) -> Vec<Turn> {
    let mut all = Vec::new();
    for (at, cell) in new.iter().enumerate() {
        if is_switch(cell) {
            let same =
                |old: &&Cell| is_switch(old) && old.name == cell.name && beside(old.at, cell.at);
            if old.iter().find(same).is_some_and(|old| old.on != cell.on) {
                all.push(Turn::Switch(at));
            }
        } else if cell.look == Look::Tray {
            let (names, Some(chosen)) = choices(new, at) else {
                continue;
            };
            for (was, _) in old
                .iter()
                .enumerate()
                .filter(|(_, old)| old.look == Look::Tray && beside(old.at, cell.at))
            {
                let (before, Some(last)) = choices(old, was) else {
                    continue;
                };
                if before != names {
                    continue;
                }
                let ([x, y, w, h], tray) = (old[last].at, old[was].at);
                let from = [x - tray[0], y - tray[1], w, h];
                let [nx, ny, ..] = new[chosen].at;
                let here = [nx - cell.at[0], ny - cell.at[1]];
                if (from[0] - here[0]).abs() > 1.0 || (from[1] - here[1]).abs() > 1.0 {
                    all.push(Turn::Slides {
                        tray: at,
                        chosen,
                        from,
                    });
                }
                break;
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(on: bool, which: usize, down: f32) -> Vec<Cell> {
        let mut all = vec![
            Cell::new([0.0, down, 300.0, 40.0], Look::Toggle(18.0), "Names").chosen(on),
            Cell::new([0.0, 50.0 + down, 160.0, 34.0], Look::Tray, ""),
        ];
        for (nth, name) in ["Light", "Dark"].into_iter().enumerate() {
            let at = [3.0 + nth as f32 * 77.0, 53.0 + down, 77.0, 28.0];
            all.push(Cell::new(at, Look::Segment, name).chosen(nth == which));
        }
        all
    }

    #[test]
    fn a_figure_that_goes_on_is_the_same_thing() {
        let of = |all: [&str; 2]| {
            all.map(|name| Cell::new([0.0; 4], Look::Head, name))
                .to_vec()
        };
        assert!(alike(&of(["14:30", "Focus"]), &of(["14:29", "Focus"])));
        assert!(!alike(&of(["Open", "Mail"]), &of(["Open", "Code"])));
        assert!(!alike(&of(["Open", "Mail"]), &of(["Open", "Mail"])[..1]));
    }

    #[test]
    fn what_was_turned_is_known_even_if_it_is_lower_now() {
        assert_eq!(turns(&page(true, 0, 0.0), &page(true, 0, 0.0)), []);
        assert_eq!(
            turns(&page(true, 0, 0.0), &page(false, 0, 24.0)),
            [Turn::Switch(0)]
        );
        let slides = Turn::Slides {
            tray: 1,
            chosen: 3,
            from: [3.0, 3.0, 77.0, 28.0],
        };
        assert_eq!(turns(&page(true, 0, 0.0), &page(true, 1, 24.0)), [slides]);
        assert_eq!(turns(&[], &page(true, 1, 0.0)), [], "another page");
    }
}
