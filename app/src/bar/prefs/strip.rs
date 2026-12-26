//! The dock as it is, in the page of the apps: one bar, in its order, with its
//! lines as thin as they are. What is picked opens under it.
use super::super::cards;
use super::super::flyout::COLOURS;
use super::super::sheet::{Act, Cell, Kind, Look, Menu};
use super::super::tiles::name_of;
use super::apps::{act, face, kind, tile};
use super::build::{words, Build};
use crate::colour::parse;
use crate::config::PinnedApp;
use serde_json::{json, Value};
use std::ops::Range;

const GAP: f32 = 6.0;
/// A line of the dock is this wide for the hand, and thinner for the eye.
const LINE: f32 = 12.0;
const MOST: f32 = 44.0;
const LEAST: f32 = 34.0;
/// Around the icons, on the bar; and around the bar.
const PAD: f32 = 10.0;
const AROUND: f32 = 20.0;

/// How large the icons are and which go in each row, so that all is seen: one
/// row as long as they can be told apart, and then as few as it takes, broken
/// where the person has a line.
fn fold(lines: &[bool], room: f32) -> (f32, Vec<Range<usize>>) {
    let long = |some: &[bool], side: f32| -> f32 {
        let all = some
            .iter()
            .map(|line| if *line { LINE } else { side } + GAP);
        (all.sum::<f32>() - GAP).max(0.0)
    };
    let mut side = MOST;
    while side >= LEAST {
        if long(lines, side) <= room {
            return (side, std::iter::once(0..lines.len()).collect());
        }
        side -= 1.0;
    }
    let side = 40.0;
    let mut rows = Vec::new();
    let mut from = 0;
    while from < lines.len() {
        let mut to = from + 1;
        while to < lines.len() && long(&lines[from..=to], side) <= room {
            to += 1;
        }
        if to < lines.len() {
            // After the last line, if it does not leave the row half empty.
            let line = (from..to).rev().find(|at| lines[*at]);
            let line = line.filter(|at| long(&lines[from..=*at], side) > room * 0.55);
            to = line.map_or(to, |at| at + 1);
        }
        rows.push(from..to);
        from = to;
    }
    (side, rows)
}

pub(super) fn strip(to: &mut Build, all: &[PinnedApp]) {
    let lines: Vec<bool> = all.iter().map(|pin| pin.kind == "separator").collect();
    let (side, rows) = fold(&lines, to.wide - 2.0 * (AROUND + PAD));
    let long = |row: &Range<usize>| -> f32 {
        let each = row.clone().map(|at| if lines[at] { LINE } else { side });
        each.map(|wide| wide + GAP).sum::<f32>() - GAP
    };
    let wide = rows.iter().map(long).fold(MOST, f32::max) + 2.0 * PAD;
    let many = rows.len().max(1) as f32;
    let tall = many * (side + GAP) - GAP + 2.0 * PAD;
    let stage = [to.x, to.y, to.wide, tall + 2.0 * AROUND];
    let bar = [to.x + (to.wide - wide) / 2.0, to.y + AROUND, wide, tall];
    to.push(Cell::new(
        stage,
        Look::Bench([bar[0] - to.x, AROUND, wide, tall]),
        "",
    ));
    if all.is_empty() {
        let says = to.t("overhaul.empty");
        let look = Look::Words {
            size: 13.0,
            bold: false,
            quiet: true,
            middle: true,
        };
        to.push(Cell::new(bar, look, says));
    }
    for (nth, row) in rows.iter().enumerate() {
        // One row is in the middle; several begin together.
        let mut x = bar[0] + PAD;
        let y = bar[1] + PAD + nth as f32 * (side + GAP);
        for at in row.clone() {
            let pin = &all[at];
            let wide = if lines[at] { LINE } else { side };
            icon(to, pin, [x, y, wide, side]);
            x += wide + GAP;
        }
    }
    to.y += stage[3] + 14.0;
}

fn icon(to: &mut Build, pin: &PinnedApp, at: [f32; 4]) {
    let line = pin.kind == "separator";
    let missing = to.state.facts.missing.contains(&pin.id);
    let name = if line {
        to.t("m.separator").to_string()
    } else {
        name_of(pin, to.words)
    };
    let says = if missing {
        to.t("library.missing").to_string()
    } else {
        kind(pin, to.words)
    };
    let on = to.state.opened.as_ref() == Some(&pin.id) || to.state.chosen.contains(&pin.id);
    let cell = Cell::new(at, Look::Pin(line, missing), name).says(says);
    let cell = cell.of(&*pin.id).chosen(on).menu(Menu::Pin(pin.id.clone()));
    if !line {
        // The bin is only drawn, with nothing around it: as large as the rest.
        let less = if pin.kind == "trash" { 9.0 } else { 0.0 };
        let [x, y, w, h] = at;
        let inside = [x + less, y + less, w - 2.0 * less, h - 2.0 * less];
        to.push(match pin.kind.as_str() {
            "widget" => {
                let widget = cards::widget_of(pin);
                let look = Look::Tinted(cards::glyph_of(widget), cards::accent(widget));
                Cell::new(inside, look, "")
            }
            _ => face(pin, inside, to.text("groupLook", "mosaic")),
        });
    }
    // Over its icon: what tells that it is picked is around it.
    to.push(cell.does(act("pin-fold", &pin.id)));
}

fn quiet(says: &str) -> (Look, String) {
    (words(12.5, false, true), says.to_string())
}

/// What is picked: what it is, what it has and what can be done with it.
pub(super) fn picked(to: &mut Build, pin: &PinnedApp) {
    let whole = to.cells.len();
    let (x, wide, top) = (to.x + 16.0, to.wide - 32.0, to.y);
    to.push(Cell::new([to.x, top, to.wide, 0.0], Look::Held, ""));
    to.y += 14.0;
    let named = matches!(pin.kind.as_str(), "app" | "folder" | "group" | "action");
    let more = [x + wide - 32.0, to.y, 32.0, 32.0];
    let menu = Act::Menu(Menu::Pin(pin.id.clone()));
    to.push(Cell::new(more, Look::Icon("more"), to.t("library.more")).does(menu));
    let mut right = more[0] - 8.0;
    if pin.kind == "group" {
        right = colours(to, pin, right);
    }
    let name = if pin.kind == "separator" {
        to.t("m.separator").to_string()
    } else {
        name_of(pin, to.words)
    };
    let mut from = x;
    if named {
        let long = ((right - x) * 0.55).clamp(120.0, 240.0);
        to.field(
            "pin.name",
            [x, to.y, long, 32.0],
            to.t("refine.name"),
            &pin.name,
        );
        from += long + 12.0;
    } else {
        let long = ((to.measure)(&name, 15.0, 600) + 6.0).min(right - x);
        to.push(Cell::new(
            [x, to.y + 5.0, long, 22.0],
            words(15.0, true, false),
            &*name,
        ));
        from += long + 10.0;
    }
    if right - from > 60.0 && pin.kind != "separator" {
        let (look, says) = quiet(&kind(pin, to.words));
        to.push(Cell::new(
            [from, to.y + 7.0, right - from, 18.0],
            look,
            says,
        ));
    }
    to.y += 44.0;
    if to.state.facts.missing.contains(&pin.id) {
        let was = (to.x, to.wide);
        (to.x, to.wide) = (x, wide);
        let find = Some((to.t("apps.reassign"), act("relocate", &pin.id)));
        to.notice(2, to.t("apps.missing"), find);
        (to.x, to.wide) = was;
    }
    if pin.kind == "group" {
        held(to, pin, [x, wide]);
    }
    let last = [x, wide];
    deeds(to, pin, last);
    to.cells[whole].at[3] = to.y - top;
    to.y += 22.0;
}

/// A few colours for a group, and none; from the right.
fn colours(to: &mut Build, pin: &PinnedApp, right: f32) -> f32 {
    let now = pin.style.as_ref().and_then(|style| style["color"].as_str());
    let now = now.unwrap_or("").to_lowercase();
    let (side, gap) = (22.0, 6.0);
    let room = to.wide * 0.45;
    let many = (((room + gap) / (side + gap)).floor() as usize).clamp(1, 8);
    let set = |value: Value| Act::Style(pin.id.clone(), "color", value);
    let mut x = right - many as f32 * (side + gap);
    let first = x;
    let place = |x: f32| [x, to.y + 5.0, side, side];
    let auto = Cell::new(place(x), Look::Icon("grid"), to.t("group.auto"));
    let mut cells = vec![auto.chosen(now.is_empty()).does(set(Value::Null))];
    // Some of all of them, and not the first ones, that are alike.
    for nth in 0..many - 1 {
        let (name, hex) = COLOURS[nth * COLOURS.len() / (many - 1)];
        x += side + gap;
        let colour = parse(hex).unwrap_or_default();
        let cell = Cell::new(place(x), Look::Swatch(colour), name).chosen(now == hex);
        cells.push(cell.does(set(json!(hex))));
    }
    to.cells.extend(cells);
    first - 8.0
}

/// What a group holds, and a place for one more.
fn held(to: &mut Build, group: &PinnedApp, [x, wide]: [f32; 2]) {
    let room = wide + GAP;
    let many = (room / (92.0 + GAP)).floor().max(1.0);
    let each = room / many - GAP;
    let long = |pin: &PinnedApp| to.tall(&name_of(pin, to.words), 12.0, each - 8.0) > 20.0;
    let lost = |pin: &PinnedApp| to.state.facts.missing.contains(&pin.id);
    let two = group.children.iter().any(|pin| long(pin) || lost(pin));
    let high = if two { 96.0 } else { 80.0 };
    let place = |at: usize, top: f32| {
        let (column, row) = (at as f32 % many, (at as f32 / many).floor());
        [
            x + column * (each + GAP),
            top + row * (high + GAP),
            each,
            high,
        ]
    };
    let top = to.y;
    for (at, child) in group.children.iter().enumerate() {
        tile(to, child, place(at, top));
    }
    let [left, y, each, _] = place(group.children.len(), top);
    let add = [left + (each - 72.0) / 2.0, y + 8.0, 72.0, 66.0];
    let on = to.state.aims.as_ref() == Some(&group.id);
    let add = Cell::new(add, Look::New, to.t("strip.addHere")).chosen(on);
    to.push(add.does(act("aim", &group.id)));
    let rows = (group.children.len() as f32 / many).floor() + 1.0;
    to.y = top + rows * (high + GAP) + 6.0;
}

/// The buttons, as many as fit in each row; to take it off, at the far end.
fn deeds(to: &mut Build, pin: &PinnedApp, [left, wide]: [f32; 2]) {
    let id = || pin.id.clone();
    let mut all: Vec<(&'static str, &str, Act)> = Vec::new();
    let opens = match pin.kind.as_str() {
        "group" => Some(("palette", "strip.colour")),
        "widget" => Some(("sliders", "refine.customize")),
        "app" | "folder" | "action" => Some(("image", "strip.icon")),
        _ => None,
    };
    if let Some((glyph, key)) = opens {
        all.push((glyph, to.t(key), act("pin-open", &pin.id)));
    }
    if pin.kind == "group" {
        all.push(("ungroup", to.t("strip.apart"), Act::Ungroup(id())));
    }
    if pin.kind != "separator" {
        all.push(("minus", to.t("strip.lineAfter"), Act::Separator(id())));
    }
    all.push(("trash", to.t("m.remove"), Act::Remove(id())));
    let last = all.len() - 1;
    let mut x = left;
    for (at, (glyph, says, does)) in all.into_iter().enumerate() {
        let long = (to.measure)(says, 13.0, 600) + 48.0;
        if x + long > left + wide && x > left {
            x = left;
            to.y += 38.0;
        }
        if at == last {
            x = left + wide - long;
        }
        let kind = if at == last { Kind::Quiet } else { Kind::Plain };
        let look = Look::Button { glyph, kind };
        to.push(Cell::new([x, to.y, long, 32.0], look, says).does(does));
        x += long + 8.0;
    }
    to.y += 46.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_one_row_as_long_as_it_can_and_then_breaks_at_a_line() {
        let (side, rows) = fold(&[false, true, false, false], 800.0);
        assert!(side == MOST && rows.len() == 1 && rows[0] == (0..4));
        // The dock that was seen as a chess board: 14 things and 8 lines.
        let dock: Vec<bool> = "-|-|-|-|-|-|-|-----|--".chars().map(|c| c == '|').collect();
        let (side, rows) = fold(&dock, 706.0);
        assert!(side >= LEAST && rows.len() == 1, "{side} {rows:?}");
        let (side, rows) = fold(&dock, 420.0);
        assert_eq!((side, rows.len()), (40.0, 2));
        assert!(dock[rows[0].end - 1], "it breaks after a line");
        let many = vec![false; 60];
        let (_, rows) = fold(&many, 700.0);
        assert_eq!(rows.iter().map(ExactSizeIterator::len).sum::<usize>(), 60);
        assert!(rows.windows(2).all(|two| two[0].end == two[1].start));
        assert!(fold(&[], 700.0).1.iter().all(Range::is_empty));
    }

    #[test]
    fn what_is_picked_fits_and_says_what_can_be_done_with_it() {
        let app = |id: &str| json!({ "id": id, "name": format!("App {id}"), "path": format!("C:/{id}.exe"), "kind": "app" });
        let mut now = serde_json::to_value(crate::config::Config::default()).unwrap();
        now["pinned"] = json!([
            app("a"),
            { "id": "l", "name": "", "path": "", "kind": "separator" },
            { "id": "g", "name": "Design and video", "path": "", "kind": "group",
              "children": [app("b"), app("c"), app("d"), app("e"), app("f"), app("h")] },
            { "id": "w", "name": "", "path": "", "kind": "widget", "widget": "clock" },
        ]);
        let mut prefs = super::super::Prefs {
            page: "apps",
            ..Default::default()
        };
        prefs.facts.missing.insert("a".into());
        for wide in [720.0, 900.0, 1500.0] {
            for lang in ["en", "es", "de"] {
                for id in ["a", "l", "g", "w"] {
                    prefs.opened = Some(id.into());
                    let sheet = super::super::tests::drawn(&prefs, &now, wide, lang);
                    let [low, high] = [0.0, wide + 0.5];
                    for cell in &sheet.cells {
                        let [x, _, w, _] = cell.at;
                        assert!(x >= low && x + w <= high, "{lang} {wide} {id} {cell:?}");
                    }
                    let does = |act: &Act| {
                        sheet
                            .cells
                            .iter()
                            .any(|cell| cell.act.as_ref() == Some(act))
                    };
                    assert!(does(&Act::Remove(id.into())), "{id}");
                    assert_eq!(does(&Act::Ungroup(id.into())), id == "g");
                    assert_eq!(does(&act("aim", id)), id == "g");
                }
            }
        }
    }
}
