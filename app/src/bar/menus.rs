//! What each menu of the right click has, as the person wants it: what is in
//! sight, what is a step away and what is not there, in their order.
use crate::config::Config;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Where {
    Front,
    More,
    Off,
}

/// Something a menu may have: how it is known, its name, its glyph, what it
/// goes with and where it is until it is changed.
pub(crate) struct Entry {
    pub key: &'static str,
    pub label: &'static str,
    pub glyph: &'static str,
    part: u8,
    usual: Where,
}

const fn one(key: &'static str, label: &'static str, glyph: &'static str, part: u8) -> Entry {
    Entry {
        key,
        label,
        glyph,
        part,
        usual: Where::Front,
    }
}
const fn far(key: &'static str, label: &'static str, glyph: &'static str, part: u8) -> Entry {
    let mut far = one(key, label, glyph, part);
    far.usual = Where::More;
    far
}

const APP: [Entry; 16] = [
    one("open", "menus.k.open", "app", 0),
    one("song", "menus.k.song", "music", 1),
    one("sound", "menus.k.sound", "volume", 1),
    one("recents", "menus.k.recents", "file", 2),
    one("new", "m.newWindow", "plus", 3),
    one("update", "menus.k.update", "download", 3),
    one("close", "menus.k.close", "x", 3),
    far("admin", "m.runAsAdmin", "shield", 4),
    far("explorer", "m.showInExplorer", "folder", 4),
    far("customize", "refine.customize", "pencil", 4),
    far("organize", "refine.organize", "grid", 4),
    far("first", "m.first", "chevron-left", 5),
    far("out", "group.takeOut", "take-out", 5),
    far("remove", "m.remove", "trash", 5),
    far("group", "menus.k.group", "grid", 6),
    far("dock", "m.dockMenu", "settings", 6),
];
const FOLDER: [Entry; 11] = [
    one("open", "m.open", "folder", 0),
    one("explorer", "stack.openExplorer", "external", 0),
    one("paste", "m.pasteIn", "clipboard", 0),
    one("send", "blip.send", "send", 0),
    one("customize", "refine.customize", "pencil", 1),
    one("organize", "refine.organize", "grid", 1),
    one("first", "m.first", "chevron-left", 2),
    one("out", "group.takeOut", "take-out", 2),
    one("remove", "m.remove", "trash", 2),
    one("group", "menus.k.group", "grid", 3),
    one("dock", "m.dockMenu", "settings", 3),
];
const GROUP: [Entry; 13] = [
    one("open", "menus.k.open", "folder", 0),
    one("all", "group.openAll", "external", 1),
    one("allClick", "group.openAllClick", "launch", 1),
    one("addApp", "m.addApp", "plus", 2),
    one("addFolder", "m.addFolder", "folder-plus", 2),
    one("edit", "m.editGroup", "pencil", 3),
    one("views", "refine.groupView", "grid", 3),
    one("search", "refine.searchGroup", "search", 3),
    one("apart", "group.ungroup", "ungroup", 3),
    one("close", "menus.k.close", "x", 3),
    one("organize", "refine.organize", "grid", 3),
    one("remove", "m.removeGroup", "trash", 4),
    one("dock", "m.dockMenu", "settings", 5),
];
const WIDGET: [Entry; 10] = [
    one("open", "m.open", "app", 0),
    one("details", "m.details", "sliders", 0),
    one("settings", "m.settings", "settings", 0),
    one("size", "menus.k.size", "grid", 1),
    one("organize", "refine.organize", "grid", 2),
    one("first", "m.first", "chevron-left", 3),
    one("out", "group.takeOut", "take-out", 3),
    one("remove", "m.remove", "trash", 3),
    one("group", "menus.k.group", "grid", 4),
    one("dock", "m.dockMenu", "settings", 4),
];
const DOCK: [Entry; 8] = [
    one("add", "add.open", "plus", 0),
    one("search", "launcher.menu", "search", 0),
    one("widgets", "refine.hub", "grid", 0),
    one("audio", "refine.audio", "volume", 0),
    one("organize", "refine.organize", "pencil", 1),
    one("style", "m.style", "sliders", 1),
    one("profiles", "prof.title", "sparkles", 1),
    one("settings", "m.settings", "settings", 2),
];

/// Each menu that can be changed, and what it is called.
pub(crate) const KINDS: [(&str, &str); 5] = [
    ("app", "menus.apps"),
    ("folder", "menus.folders"),
    ("group", "menus.groups"),
    ("widget", "menus.widgets"),
    ("dock", "menus.dock"),
];

/// All that a menu may have, as it comes.
pub(crate) fn entries(kind: &str) -> &'static [Entry] {
    match kind {
        "app" => &APP,
        "folder" => &FOLDER,
        "group" => &GROUP,
        "widget" => &WIDGET,
        "dock" => &DOCK,
        _ => &[],
    }
}

/// What it has as the person left it: each entry and where, in their order.
/// What is new in a version goes where it comes.
pub(crate) fn shape(menus: &Value, kind: &str) -> Vec<(&'static Entry, Where)> {
    let kept = &menus[kind];
    let list = |key: &str| -> Vec<&str> {
        let all = kept[key].as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect()
    };
    let (order, more, off, front) = (list("order"), list("more"), list("off"), list("front"));
    let of = |one: &Entry| match one.key {
        key if off.contains(&key) => Where::Off,
        key if more.contains(&key) => Where::More,
        key if front.contains(&key) => Where::Front,
        _ => one.usual,
    };
    let entries = entries(kind);
    let mut all: Vec<&Entry> = Vec::new();
    for key in &order {
        let found = entries.iter().find(|one| one.key == *key);
        all.extend(found.filter(|one| !all.iter().any(|there| there.key == one.key)));
    }
    for (nth, one) in entries.iter().enumerate() {
        if !all.iter().any(|there| there.key == one.key) {
            // After the one it comes after.
            let before = entries[..nth].iter().rev();
            let after = before
                .filter_map(|before| all.iter().position(|there| there.key == before.key))
                .next();
            all.insert(after.map_or(0, |at| at + 1), one);
        }
    }
    all.into_iter().map(|one| (one, of(one))).collect()
}

fn write(menus: &mut Value, kind: &str, all: &[(&'static Entry, Where)]) {
    let of = |place: Where| -> Vec<&str> {
        let some = all
            .iter()
            .filter(|(one, now)| *now == place && one.usual != place);
        some.map(|(one, _)| one.key).collect()
    };
    let order: Vec<&str> = all.iter().map(|(one, _)| one.key).collect();
    let usual = entries(kind).iter().map(|one| one.key);
    let mut kept = json!({});
    if !order.iter().copied().eq(usual) {
        kept["order"] = json!(order);
    }
    for (key, place) in [
        ("front", Where::Front),
        ("more", Where::More),
        ("off", Where::Off),
    ] {
        let some = of(place);
        if !some.is_empty() {
            kept[key] = json!(some);
        }
    }
    if !menus.is_object() {
        *menus = json!({});
    }
    if kept == json!({}) {
        if let Some(menus) = menus.as_object_mut() {
            menus.remove(kind);
        }
    } else {
        menus[kind] = kept;
    }
}

/// One of its entries goes somewhere else.
pub(crate) fn put(menus: &mut Value, kind: &str, key: &str, place: Where) {
    let mut all = shape(menus, kind);
    if let Some(one) = all.iter_mut().find(|(one, _)| one.key == key) {
        one.1 = place;
    }
    write(menus, kind, &all);
}

/// One goes before or after the next one that is where it is.
pub(crate) fn step(menus: &mut Value, kind: &str, key: &str, up: bool) {
    let mut all = shape(menus, kind);
    let Some(at) = all.iter().position(|(one, _)| one.key == key) else {
        return;
    };
    let same = |nth: &usize| all[*nth].1 == all[at].1;
    let to = if up {
        (0..at).rev().find(same)
    } else {
        (at + 1..all.len()).find(same)
    };
    if let Some(to) = to {
        let one = all.remove(at);
        all.insert(to, one);
    }
    write(menus, kind, &all);
}

/// Whether the person changed it.
pub(crate) fn changed(menus: &Value, kind: &str) -> bool {
    menus[kind].is_object()
}

/// What there is to show now, in its place: each thing with whether a line goes
/// before it. And whether something waits a step away.
pub(crate) fn arrange<T>(
    cfg: &Config,
    kind: &str,
    mut all: Vec<(&'static str, T)>,
    place: Where,
) -> (Vec<(bool, T)>, bool) {
    let mut out = Vec::new();
    let mut last = None;
    let mut waits = false;
    for (entry, now) in shape(&cfg.menus, kind) {
        let (own, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|(key, _)| *key == entry.key);
        all = rest;
        waits |= now == Where::More && !own.is_empty();
        if now != place {
            continue;
        }
        for (_, one) in own {
            let line = last.is_some_and(|last| last != entry.part);
            out.push((line, one));
            last = Some(entry.part);
        }
    }
    (out, waits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(menus: &Value, place: Where) -> Vec<&'static str> {
        let all = shape(menus, "app").into_iter();
        all.filter(|(_, now)| *now == place)
            .map(|(one, _)| one.key)
            .collect()
    }

    #[test]
    fn it_is_as_it_comes_until_it_is_changed_and_can_go_back() {
        let mut menus = json!({});
        assert_eq!(keys(&menus, Where::Front)[..3], ["open", "song", "sound"]);
        assert!(keys(&menus, Where::More).contains(&"remove") && !changed(&menus, "app"));
        put(&mut menus, "app", "remove", Where::Front);
        put(&mut menus, "app", "song", Where::Off);
        assert_eq!(keys(&menus, Where::Off), ["song"]);
        assert_eq!(keys(&menus, Where::Front).last(), Some(&"remove"));
        assert!(changed(&menus, "app") && !changed(&menus, "dock"));
        put(&mut menus, "app", "remove", Where::More);
        put(&mut menus, "app", "song", Where::Front);
        assert_eq!(menus, json!({}), "nothing is kept of what is as it comes");
    }

    #[test]
    fn what_goes_up_or_down_does_so_among_the_ones_it_is_with() {
        let mut menus = json!({});
        step(&mut menus, "app", "remove", true);
        let more = keys(&menus, Where::More);
        let at = |key| more.iter().position(|one| *one == key);
        assert!(at("remove") < at("out"), "{more:?}");
        step(&mut menus, "app", "open", true);
        assert_eq!(keys(&menus, Where::Front)[0], "open", "it was the first");
        step(&mut menus, "app", "sound", true);
        assert_eq!(keys(&menus, Where::Front)[1], "sound");
        step(&mut menus, "app", "sound", false);
        step(&mut menus, "app", "remove", false);
        assert_eq!(menus, json!({}));
    }

    #[test]
    fn what_a_version_adds_goes_after_what_it_comes_after() {
        let menus =
            json!({ "app": { "order": ["remove", "open", "nothing", "open"], "off": ["gone"] } });
        let all: Vec<&str> = shape(&menus, "app")
            .iter()
            .map(|(one, _)| one.key)
            .collect();
        assert_eq!(all.len(), APP.len());
        assert_eq!(all[..4], ["remove", "group", "dock", "open"]);
    }

    #[test]
    fn what_there_is_goes_in_its_place_with_a_line_between_parts() {
        let mut cfg = Config::default();
        let there = || vec![("remove", 'r'), ("open", 'o'), ("close", 'c'), ("new", 'n')];
        let (front, waits) = arrange(&cfg, "app", there(), Where::Front);
        assert_eq!(front, [(false, 'o'), (true, 'n'), (false, 'c')]);
        assert!(waits);
        let mut menus = cfg.menus.clone();
        put(&mut menus, "app", "remove", Where::Off);
        cfg.menus = menus;
        let (more, waits) = arrange(&cfg, "app", there(), Where::More);
        assert!(more.is_empty() && !waits);
    }
}
