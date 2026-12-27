//! What of Booki is used, and what each menu has: what is not wanted is not
//! there.
use super::super::menu::{self, Around};
use super::super::menus::{self, Where};
use super::super::pins;
use super::super::sheet::{Act, Cell, Kind, Look, Menu};
use super::build::{words, Build};
use super::Pref;
use crate::config::{Config, PinnedApp};
use serde_json::Value;

/// The parts that can be turned off: where that is kept, what it is called,
/// what it does and its glyph.
const PARTS: [(&str, &str, &str, &str); 5] = [
    (
        "parts.assistant",
        "assist.title",
        "parts.assistant",
        "sparkles",
    ),
    ("parts.profiles", "tab.profiles", "parts.profiles", "copy"),
    ("parts.plugins", "plugins.title", "parts.plugins", "plugins"),
    ("parts.day", "day.title", "parts.day", "clock"),
    ("parts.activity", "activity.title", "parts.activity", "undo"),
];

fn act(what: &'static str, about: String) -> Act {
    Act::Pref(Pref::Do(what, about))
}

/// Pages that are not in the list, as their part is not used.
pub(crate) fn hidden(parts: &Value) -> Vec<&'static str> {
    let off = |part: &str| parts[part] == false;
    let mut all = Vec::new();
    for (part, pages) in [
        ("profiles", &["profiles"][..]),
        ("assistant", &["assistant"]),
        ("plugins", &["plugins"]),
        ("activity", &["activity"]),
    ] {
        if off(part) {
            all.extend(pages);
        }
    }
    all
}

/// The same, as few words as they take: for the first start.
pub(super) fn flags(to: &mut Build) {
    let all = PARTS.map(|(path, name, _, glyph)| (path, true, glyph, to.t(name)));
    to.flags(&all);
}

pub(super) fn page(to: &mut Build) {
    to.title("grid", to.t("parts.title"), to.t("parts.hint"));
    to.open();
    for (path, name, says, _) in PARTS {
        to.toggle(path, true, to.t(name), to.t(says));
    }
    let hint = to.t("learn.onHint");
    to.toggle(
        "usageRecommendationsEnabled",
        true,
        to.t("learn.title"),
        hint,
    );
    to.end("");
    to.open();
    to.leads(to.t("menus.title"), to.t("menus.hint"), "menus");
    to.end("");
}

pub(super) fn menus(to: &mut Build) {
    to.title("list", to.t("menus.title"), to.t("menus.hint"));
    let kind = to.state.kind;
    let many = menus::KINDS.len() as f32;
    let part = (to.wide - 8.0 * (many - 1.0)) / many;
    for (nth, (one, name)) in menus::KINDS.into_iter().enumerate() {
        let on = one == kind;
        let place = [to.x + nth as f32 * (part + 8.0), to.y, part, 34.0];
        let look = Look::Button {
            glyph: "",
            kind: if on { Kind::Primary } else { Kind::Plain },
        };
        let cell = Cell::new(place, look, to.t(name)).chosen(on);
        to.push(cell.does(act("menu-of", one.into())));
    }
    to.y += 50.0;
    // How it is, beside what it may have; under it when there is no room.
    let (whole, x, top) = (to.wide, to.x, to.y);
    let beside = whole >= 640.0;
    if beside {
        to.wide = whole - 300.0;
    }
    list(to, kind);
    let end = to.y;
    if beside {
        (to.x, to.wide, to.y) = (x + whole - 280.0, 280.0, top);
    }
    seen(to, kind);
    (to.x, to.wide) = (x, whole);
    to.y = to.y.max(end);
}

/// Each thing it may have: where it is, and its place among the others.
fn list(to: &mut Build, kind: &'static str) {
    let all = menus::shape(&to.now["menus"], kind);
    for (place, title) in [
        (Where::Front, "menus.front"),
        (Where::More, "menus.more"),
        (Where::Off, "menus.off"),
    ] {
        let some: Vec<_> = all.iter().filter(|(_, now)| *now == place).collect();
        if some.is_empty() {
            continue;
        }
        let head = [to.x + 4.0, to.y, to.wide - 8.0, 20.0];
        to.push(Cell::new(head, words(12.0, true, true), to.t(title)));
        to.y += 24.0;
        let last = some.len() - 1;
        for (nth, (one, _)) in some.iter().enumerate() {
            entry(to, kind, one, place, [nth == 0, nth == last]);
        }
        to.y += 12.0;
    }
    if menus::changed(&to.now["menus"], kind) {
        let says = to.t("menus.usual");
        let wide = (to.measure)(says, 13.0, 600) + 48.0;
        let look = Look::Button {
            glyph: "undo",
            kind: Kind::Plain,
        };
        let place = [to.x, to.y, wide, 32.0];
        to.push(Cell::new(place, look, says).does(act("menu-usual", kind.into())));
        to.y += 44.0;
    }
}

fn entry(to: &mut Build, kind: &str, one: &menus::Entry, now: Where, [first, last]: [bool; 2]) {
    let (x, y, wide) = (to.x, to.y, to.wide);
    to.push(Cell::new([x, y, wide, 38.0], Look::Tray, ""));
    let mark = [x + 12.0, y + 11.0, 16.0, 16.0];
    to.push(Cell::new(mark, Look::Mark(one.glyph, Kind::Plain), ""));
    let name = to.t(one.label).trim_end_matches('…');
    let long = wide - 38.0 - 5.0 * 32.0 - 14.0;
    let place = [x + 38.0, y, long, 38.0];
    to.push(Cell::new(place, words(13.0, false, false), name));
    let mut left = x + wide - 5.0 * 32.0 - 8.0;
    for (up, stops, glyph, says) in [
        (true, first, "chevron-up", "menus.up"),
        (false, last, "chevron-down", "menus.down"),
    ] {
        if !stops && now != Where::Off {
            let place = [left, y + 5.0, 28.0, 28.0];
            let about = format!("{kind} {} {}", one.key, if up { "up" } else { "down" });
            let cell = Cell::new(place, Look::Icon(glyph), to.t(says)).says(name);
            to.push(cell.does(act("menu-step", about)));
        }
        left += 32.0;
    }
    for (place, glyph, says, key) in [
        (Where::Front, "eye", "menus.front", "front"),
        (Where::More, "more", "menus.more", "more"),
        (Where::Off, "eye-off", "menus.off", "off"),
    ] {
        let at = [left, y + 5.0, 28.0, 28.0];
        let about = format!("{kind} {} {key}", one.key);
        let cell = Cell::new(at, Look::Icon(glyph), to.t(says)).says(name);
        to.push(cell.chosen(place == now).does(act("menu-put", about)));
        left += 32.0;
    }
    to.y += 42.0;
}

/// Some pin of that kind: one of the dock, or one like it.
fn like(all: &[PinnedApp], kind: &str, name: &str) -> PinnedApp {
    let mut there = all
        .iter()
        .flat_map(|pin| std::iter::once(pin).chain(&pin.children));
    let found = there.find(|pin| pin.kind == kind).cloned();
    found.unwrap_or_else(|| {
        let widget = (kind == "widget").then(|| "clock".to_string());
        PinnedApp {
            id: "like".into(),
            name: name.into(),
            path: "C:/like.exe".into(),
            kind: kind.into(),
            widget,
            ..Default::default()
        }
    })
}

/// The menu itself, as it opens now.
fn seen(to: &mut Build, kind: &'static str) {
    let head = [to.x + 4.0, to.y, to.wide - 8.0, 20.0];
    to.push(Cell::new(head, words(12.0, true, true), to.t("menus.now")));
    to.y += 24.0;
    let Ok(mut cfg) = serde_json::from_value::<Config>(to.now.clone()) else {
        return;
    };
    let mut found = menus::KINDS.into_iter();
    let name = found.find(|(one, _)| *one == kind);
    let pin = like(&cfg.pinned, kind, to.t(name.map_or("", |(_, name)| name)));
    let which = match kind {
        "dock" => Menu::Dock,
        _ => Menu::Pin(pin.id.clone()),
    };
    if kind != "dock" && pins::find(&cfg.pinned, &pin.id).is_none() {
        cfg.pinned.push(pin);
    }
    let around = Around {
        cfg: &cfg,
        world: to.eyes.world,
        open: &to.eyes.around.open,
        words: to.words,
        blip: false,
        hex: None,
        recents: Some(&[]),
        profiles: None,
        newer: None,
        away: &[],
        seen: None,
        inside: None,
        pastes: false,
        minds: None,
        guess: None,
        plays: None,
        sound: None,
        measure: to.measure,
    };
    let Some(sheet) = menu::menu(&which, &around, 2_000.0) else {
        return;
    };
    let [wide, tall] = sheet.size;
    let wide = wide.min(to.wide);
    to.push(Cell::new([to.x, to.y, wide, tall], Look::Held, ""));
    for mut cell in sheet.cells {
        cell.at[0] += to.x;
        cell.at[1] += to.y;
        cell.at[2] = cell.at[2].min(to.x + wide - cell.at[0]);
        cell.act = None;
        cell.fixed = false;
        to.push(cell);
    }
    to.y += tall + 10.0;
    let hint = to.t("menus.nowHint");
    let high = to.tall(hint, 12.0, to.wide - 8.0);
    let place = [to.x + 4.0, to.y, to.wide - 8.0, high + 2.0];
    to.push(Cell::new(place, words(12.0, false, true), hint));
    to.y += high + 16.0;
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;
    use serde_json::json;

    #[test]
    fn a_part_that_is_not_used_is_not_in_the_list() {
        let mut now = serde_json::to_value(Config::default()).unwrap();
        let names = |now: &Value| -> Vec<String> {
            let sheet = drawn(&Prefs::default(), now, 960.0, "en");
            let nav = sheet.cells.iter();
            let nav = nav.filter(|cell| matches!(cell.look, Look::Nav(..)));
            nav.map(|cell| cell.name.clone()).collect()
        };
        assert!(names(&now).contains(&"Profiles".to_string()));
        now["parts"] = json!({ "profiles": false, "assistant": false });
        let left = names(&now);
        assert!(!left.contains(&"Profiles".to_string()), "{left:?}");
        assert!(!left.contains(&"Assistant".to_string()) && left.contains(&"Plugins".to_string()));
        assert_eq!(hidden(&now["parts"]), ["profiles", "assistant"]);
    }

    #[test]
    fn each_menu_can_be_changed_and_is_seen_as_it_is() {
        let mut now = serde_json::to_value(Config::default()).unwrap();
        for lang in ["en", "es", "pt", "fr", "de"] {
            for wide in [720.0, 960.0, 1600.0] {
                for (kind, _) in menus::KINDS {
                    let prefs = Prefs {
                        page: "menus",
                        kind,
                        ..Default::default()
                    };
                    let sheet = drawn(&prefs, &now, wide, lang);
                    for cell in &sheet.cells {
                        let [x, _, w, _] = cell.at;
                        assert!(
                            x >= 0.0 && x + w <= wide + 0.5,
                            "{lang} {wide} {kind} {cell:?}"
                        );
                    }
                    let puts = |cell: &&Cell| {
                        matches!(&cell.act, Some(Act::Pref(Pref::Do("menu-put", _))))
                    };
                    let many = sheet.cells.iter().filter(puts).count();
                    assert_eq!(many, menus::entries(kind).len() * 3);
                }
            }
        }
        let shown = |now: &Value, name: &str| {
            let prefs = Prefs {
                page: "menus",
                kind: "app",
                ..Default::default()
            };
            let sheet = drawn(&prefs, now, 960.0, "en");
            let row = |cell: &&Cell| matches!(cell.look, Look::Row { .. }) && cell.name == name;
            sheet.cells.iter().any(|cell| row(&cell))
        };
        assert!(!shown(&now, "Remove from dock"));
        let mut own = json!({});
        menus::put(&mut own, "app", "remove", Where::Front);
        now["menus"] = own;
        assert!(shown(&now, "Remove from dock"));
    }
}
