//! What of Booki is used, and what each menu has: what is not wanted is not
//! there.
use super::super::menu::{self, Around};
use super::super::menus::{self, Start, Where};
use super::super::pins;
use super::super::sheet::{Act, Cell, Kind, Look, Menu};
use super::super::tiles::{stand, Picture};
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
    starts(to, kind);
    let all = menus::shape(&to.now["menus"], kind);
    let front = all.iter().filter(|(_, now)| *now == Where::Front).count();
    if front > menus::LONG {
        to.notice(0, to.t("menus.long"), None);
    }
    for (place, title) in [
        (Where::Front, "menus.front"),
        (Where::More, "menus.more"),
        (Where::Off, "menus.off"),
    ] {
        let some: Vec<_> = all.iter().filter(|(_, now)| *now == place).collect();
        if !some.is_empty() {
            let head = [to.x + 4.0, to.y, to.wide - 8.0, 20.0];
            to.push(Cell::new(head, words(12.0, true, true), to.t(title)));
            to.y += 24.0;
            let last = some.len() - 1;
            for (nth, (one, _)) in some.iter().enumerate() {
                entry(to, kind, one, place, [nth == 0, nth == last]);
            }
            to.y += 12.0;
        }
        if place == Where::Front {
            adds(
                to,
                kind,
                all.iter().filter(|(one, _)| one.own.is_some()).count(),
            );
        }
    }
}

/// Three ways to begin from, and which of them it is.
fn starts(to: &mut Build, kind: &str) {
    let now = menus::start_of(&to.now["menus"], kind);
    let label = to.t("menus.start");
    let head = [to.x + 4.0, to.y, to.wide - 8.0, 20.0];
    to.push(Cell::new(head, words(12.0, true, true), label));
    to.y += 24.0;
    let part = (to.wide - 6.0) / 3.0;
    to.push(Cell::new([to.x, to.y, to.wide, 36.0], Look::Tray, ""));
    for (nth, (start, key, how)) in [
        (Start::Short, "menus.short", "short"),
        (Start::Usual, "menus.usual", "usual"),
        (Start::Whole, "menus.whole", "whole"),
    ]
    .into_iter()
    .enumerate()
    {
        let place = [to.x + 3.0 + nth as f32 * part, to.y + 3.0, part, 30.0];
        let cell = Cell::new(place, Look::Segment, to.t(key)).says(label);
        let does = act("menu-start", format!("{kind} {how}"));
        to.push(cell.chosen(now == Some(start)).does(does));
    }
    to.y += 50.0;
}

/// Something of the person: an app by its name, a website as it is written, a
/// folder or a file.
fn adds(to: &mut Build, kind: &str, own: usize) {
    let (x, wide) = (to.x, to.wide);
    if own >= menus::OWN {
        let place = [x + 4.0, to.y, wide - 8.0, 20.0];
        to.push(Cell::new(
            place,
            words(12.0, false, true),
            to.t("menus.full"),
        ));
        to.y += 32.0;
        return;
    }
    let look = |glyph: &'static str| Look::Button {
        glyph,
        kind: Kind::Plain,
    };
    if to.state.writing != "menu.add" {
        let says = to.t("menus.add");
        let long = (to.measure)(says, 13.0, 600) + 50.0;
        let cell = Cell::new([x, to.y, long, 34.0], look("plus"), says);
        to.push(cell.does(Act::Pref(Pref::Write("menu.add"))));
        to.y += 50.0;
        return;
    }
    let field = [x, to.y, wide - 40.0, 34.0];
    to.push(Cell::new(field, Look::Field, to.t("menus.addHint")));
    let shut = [x + wide - 34.0, to.y, 34.0, 34.0];
    let shut = Cell::new(shut, Look::Icon("x"), to.t("stack.close"));
    to.push(shut.does(act("stop-writing", String::new())));
    to.y += 40.0;
    let query = super::plain(to.state.written.trim());
    let site = super::apps::site(&to.state.written);
    if let Some(site) = &site {
        let name = named(site);
        let says = to.words.with("menus.addSite", "name", &name);
        let place = [x, to.y, wide, 36.0];
        let cell = Cell::new(place, look("globe"), says);
        to.push(cell.does(act("menu-add", format!("{kind}\tweb\t{name}\t{site}"))));
        to.y += 42.0;
    }
    let shelf = to.state.facts.shelf.clone().unwrap_or_default();
    let mut found: Vec<_> = shelf.apps.iter().filter(|one| !one.tool).collect();
    found.retain(|one| super::plain(&one.name).contains(&query));
    found.sort_by_key(|one| {
        let begins = super::plain(&one.name).starts_with(&query);
        (
            !begins,
            one.used.unwrap_or(usize::MAX),
            one.name.to_lowercase(),
        )
    });
    for one in found.into_iter().take(if site.is_some() { 0 } else { 5 }) {
        let place = [x, to.y, wide, 36.0];
        let about = format!("{kind}\tapp\t{}\t{}", one.name, one.path);
        to.push(Cell::new(place, Look::Pick, &*one.name).does(act("menu-add", about)));
        let picture = Look::Face(
            Picture::Of(one.path.clone()),
            stand(&one.name, &one.path, "app"),
        );
        to.push(Cell::new([x + 10.0, to.y + 9.0, 18.0, 18.0], picture, ""));
        to.y += 38.0;
    }
    to.y += 4.0;
    let mut left = x;
    for (glyph, key, does) in [
        ("folder", "menus.addFolder", "menu-folder"),
        ("file", "menus.addFile", "menu-file"),
    ] {
        let says = to.t(key);
        let long = (to.measure)(says, 13.0, 600) + 48.0;
        let cell = Cell::new([left, to.y, long, 32.0], look(glyph), says);
        to.push(cell.does(act(does, kind.into())));
        left += long + 8.0;
    }
    to.y += 48.0;
}

/// What a website is called: where it is, with no more.
pub(crate) fn named(site: &str) -> String {
    let host = site.split("://").nth(1).unwrap_or(site);
    let host = host.split(['/', '?', '#']).next().unwrap_or(host);
    host.trim_start_matches("www.").to_string()
}

fn entry(to: &mut Build, kind: &str, one: &menus::Entry, now: Where, [first, last]: [bool; 2]) {
    let (x, y, wide) = (to.x, to.y, to.wide);
    to.push(Cell::new([x, y, wide, 38.0], Look::Tray, ""));
    let mark = [x + 12.0, y + 11.0, 16.0, 16.0];
    to.push(Cell::new(mark, Look::Mark(one.glyph, Kind::Plain), ""));
    let name = match &one.own {
        Some((name, _)) => name.as_str(),
        None => to.t(one.label).trim_end_matches('…'),
    };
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
        left += 32.0;
        let about = format!("{kind} {} {key}", one.key);
        // What the person put there is not hidden: it goes.
        if one.own.is_some() && place == Where::Off {
            let gone = Cell::new(at, Look::Icon("trash"), to.t("menus.gone")).says(name);
            to.push(gone.does(act("menu-gone", about)));
            continue;
        }
        let cell = Cell::new(at, Look::Icon(glyph), to.t(says)).says(name);
        to.push(cell.chosen(place == now).does(act("menu-put", about)));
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
        least: 0.0,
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
        let adding = Prefs {
            page: "menus",
            writing: "menu.add",
            written: "www.example.com/hello".into(),
            ..Default::default()
        };
        let sheet = drawn(&adding, &now, 960.0, "en");
        let add = act(
            "menu-add",
            "app\tweb\texample.com\thttps://www.example.com/hello".into(),
        );
        assert!(sheet
            .cells
            .iter()
            .any(|cell| cell.act.as_ref() == Some(&add)));
        let mut own = json!({});
        menus::add(
            &mut own,
            "app",
            ("1", "web"),
            ["example.com", "https://example.com"],
        );
        menus::put(&mut own, "app", "remove", Where::Front);
        now["menus"] = own;
        assert!(shown(&now, "Remove from dock") && shown(&now, "example.com"));
    }
}
