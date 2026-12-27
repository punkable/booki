//! What OpenLogi knows of a mouse or a keyboard, in the panel of the devices:
//! said under its name, and open, what can be changed of it.
use super::gauge::{said, INNER, PAD};
use super::links::Link;
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use crate::kin::logi::Fine;

/// The one that is of a device with that name: each program tells it its way.
pub(crate) fn of<'a>(all: Option<&'a [Fine]>, name: &str) -> Option<&'a Fine> {
    let plain = |name: &str| {
        let name = name.to_lowercase().replace("logitech ", "");
        name.replace([' ', '-'], "")
    };
    let name = plain(name);
    all?.iter().find(|one| plain(&one.name) == name)
}

/// "1200 DPI · 1000 Hz · Computer 2".
pub(crate) fn facts(fine: &Fine, words: &Words) -> String {
    let mut all = Vec::new();
    if let Some((speed, _)) = &fine.speed {
        all.push(format!("{speed} DPI"));
    }
    if let Some(rate) = fine.rate {
        all.push(format!("{rate} Hz"));
    }
    if fine.homes.len() > 1 {
        let own = fine.homes.iter().find(|(.., here)| *here);
        all.extend(own.map(|(n, ..)| words.with("fine.home", "n", &n.to_string())));
    }
    all.join(" · ")
}

/// It has something to open for.
pub(crate) fn opens(fine: &Fine) -> bool {
    fine.speed.is_some() || fine.free.is_some() || fine.homes.len() > 1
}

/// The speed next to this one, a step that is felt and that it has.
fn beside(speed: u32, all: &[u32], more: bool) -> Option<u32> {
    const STEP: u32 = 200;
    let far = |one: &&u32| one.abs_diff(speed) >= STEP;
    if more {
        let mut up = all.iter().filter(|one| **one > speed);
        up.clone().find(far).or(up.next_back()).copied()
    } else {
        let mut down = all.iter().rev().filter(|one| **one < speed);
        down.clone().find(far).or(down.next_back()).copied()
    }
}

/// What can be seen and changed of it, from `y` down; says where it ends.
pub(crate) fn cells(cells: &mut Vec<Cell>, mut y: f32, fine: &Fine, words: &Words) -> f32 {
    const TALL: f32 = 40.0;
    let end = PAD + INNER;
    let name = |cells: &mut Vec<Cell>, y: f32, says: &str| {
        let look = said(12.5, false, false, false);
        cells.push(Cell::new([PAD + 12.0, y, 150.0, TALL], look, says));
    };
    if let Some((speed, all)) = &fine.speed {
        name(cells, y, words.get("fine.speed"));
        let mut key = |x: f32, glyph, says: &str, more: bool| {
            let Some(next) = beside(*speed, all, more) else {
                return;
            };
            let at = [x, y + 5.0, 30.0, 30.0];
            let act = Act::Link(Link::Speed(fine.id.clone(), next));
            cells.push(Cell::new(at, Look::Icon(glyph), says).does(act));
        };
        key(end - 146.0, "minus", words.get("fine.slower"), false);
        key(end - 38.0, "plus", words.get("fine.faster"), true);
        let look = said(13.0, true, false, true);
        let place = [end - 116.0, y, 78.0, TALL];
        cells.push(Cell::new(place, look, format!("{speed} DPI")));
        y += TALL;
    }
    if let Some(free) = fine.free {
        name(cells, y, words.get("fine.wheel"));
        let wide = 84.0;
        let from = end - 8.0 - wide * 2.0 - 6.0;
        let tray = [from, y + 4.0, wide * 2.0 + 6.0, 32.0];
        cells.push(Cell::new(tray, Look::Tray, ""));
        for (at, (says, own)) in [("fine.free", true), ("fine.steps", false)]
            .into_iter()
            .enumerate()
        {
            let place = [from + 3.0 + at as f32 * wide, y + 7.0, wide, 26.0];
            let act = Act::Link(Link::Wheel(fine.id.clone(), own));
            let one = Cell::new(place, Look::Segment, words.get(says));
            cells.push(one.chosen(own == free).does(act));
        }
        y += TALL;
    }
    if fine.homes.len() > 1 {
        for (number, own, here) in &fine.homes {
            let home = words.with("fine.home", "n", &number.to_string());
            let says = match own.as_str() {
                "" => home,
                own => format!("{home} · {own}"),
            };
            let glyph = [PAD + 12.0, y + 7.0, 14.0, 14.0];
            let mark = if *here { "check" } else { "dock" };
            cells.push(Cell::new(glyph, Look::Mark(mark, Kind::Quiet), ""));
            let look = said(12.0, *here, !*here, false);
            cells.push(Cell::new([PAD + 34.0, y, INNER - 46.0, 28.0], look, says));
            y += 28.0;
        }
        y += 4.0;
    }
    y + 6.0
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn fine() -> Fine {
        Fine {
            id: "a".into(),
            name: "MX Master 3S".into(),
            speed: Some((1000, (4..=80).map(|n| n * 50).collect())),
            free: Some(false),
            rate: Some(125),
            homes: vec![(1, "macOS".into(), false), (2, String::new(), true)],
        }
    }

    #[test]
    fn it_is_the_same_device_however_each_program_writes_it() {
        let all = [fine()];
        for name in ["MX Master 3S", "Logitech MX Master 3S", "mx master-3s"] {
            assert!(of(Some(&all), name).is_some(), "{name}");
        }
        assert!(of(Some(&all), "MX Master 3").is_none());
        assert!(of(None, "MX Master 3S").is_none());
    }

    #[test]
    fn it_says_what_it_knows_and_offers_only_what_it_has() {
        let words = words("en");
        assert_eq!(facts(&fine(), words), "1000 DPI · 125 Hz · Computer 2");
        assert_eq!(facts(&Fine::default(), words), "");
        assert!(!opens(&Fine::default()));
        let mut all = Vec::new();
        cells(&mut all, 0.0, &fine(), words);
        let acts: Vec<_> = all.iter().filter_map(|cell| cell.act.clone()).collect();
        assert_eq!(
            acts,
            [
                Act::Link(Link::Speed("a".into(), 800)),
                Act::Link(Link::Speed("a".into(), 1200)),
                Act::Link(Link::Wheel("a".into(), true)),
                Act::Link(Link::Wheel("a".into(), false)),
            ]
        );
    }

    #[test]
    fn a_step_is_felt_and_ends_where_the_device_does() {
        assert_eq!(beside(1000, &[400, 800, 1000, 1600], true), Some(1600));
        assert_eq!(beside(1000, &[950, 1000, 1050], true), Some(1050));
        assert_eq!(beside(400, &[400, 800], false), None);
    }
}
