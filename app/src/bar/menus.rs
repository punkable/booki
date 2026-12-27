//! What each menu of the right click has, as the person wants it: what is in
//! sight, what is a step away and what is not there, in their order.
use crate::config::Config;
use serde_json::{json, Value};
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Where {
    Front,
    More,
    Off,
}

/// Something a menu may have: how it is known, its name, its glyph, what it
/// goes with and where it is until it is changed.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub key: Cow<'static, str>,
    pub label: &'static str,
    /// What the person put there: its name and what it opens.
    pub own: Option<(String, String)>,
    pub glyph: &'static str,
    part: u8,
    usual: Where,
}
/// How many of their own a menu takes, and from how many things it is long.
pub(crate) const OWN: usize = 6;
pub(crate) const LONG: usize = 11;
/// With these, and after what the app itself has.
const PART: u8 = 2;

const fn one(key: &'static str, label: &'static str, glyph: &'static str, part: u8) -> Entry {
    Entry {
        key: Cow::Borrowed(key),
        label,
        own: None,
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

static APP: [Entry; 16] = [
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
static FOLDER: [Entry; 11] = [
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
static GROUP: [Entry; 13] = [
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
static WIDGET: [Entry; 11] = [
    one("open", "m.open", "app", 0),
    one("details", "m.details", "sliders", 0),
    one("form", "gallery.change", "palette", 0),
    one("settings", "m.settings", "settings", 0),
    one("size", "menus.k.size", "grid", 1),
    one("organize", "refine.organize", "grid", 2),
    one("first", "m.first", "chevron-left", 3),
    one("out", "group.takeOut", "take-out", 3),
    one("remove", "m.remove", "trash", 3),
    one("group", "menus.k.group", "grid", 4),
    one("dock", "m.dockMenu", "settings", 4),
];
static DOCK: [Entry; 9] = [
    one("add", "add.open", "plus", 0),
    one("search", "launcher.menu", "search", 0),
    one("widgets", "refine.hub", "grid", 0),
    one("gallery", "gallery.open", "palette", 0),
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

/// What the person put in a menu.
fn owned(kept: &Value) -> Vec<Entry> {
    let all = kept["own"].as_array().into_iter().flatten().take(OWN);
    let one = |own: &Value| {
        let text = |key: &str| own[key].as_str().unwrap_or("").to_string();
        let (id, name, path) = (text("id"), text("name"), text("path"));
        let glyph = match own["kind"].as_str() {
            Some("web") => "globe",
            Some("folder") => "folder",
            Some("file") => "file",
            _ => "launch",
        };
        (!id.is_empty() && !path.is_empty()).then_some(Entry {
            key: Cow::Owned(id),
            label: "",
            own: Some((name, path)),
            glyph,
            part: PART,
            usual: Where::Front,
        })
    };
    all.filter_map(one).collect()
}

/// All that a menu may have: as it comes, and what the person put after what
/// goes with it.
fn whole(kept: &Value, kind: &str) -> Vec<Entry> {
    let mut all = entries(kind).to_vec();
    let end = all
        .iter()
        .rposition(|one| one.usual == Where::Front && one.part <= PART);
    let end = end.map_or(all.len(), |at| at + 1);
    all.splice(end..end, owned(kept));
    all
}

/// What it has as the person left it: each entry and where, in their order.
/// What is new in a version goes where it comes.
pub(crate) fn shape(menus: &Value, kind: &str) -> Vec<(Entry, Where)> {
    let kept = &menus[kind];
    let list = |key: &str| -> Vec<&str> {
        let all = kept[key].as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect()
    };
    let (order, more, off, front) = (list("order"), list("more"), list("off"), list("front"));
    let of = |one: &Entry| match &*one.key {
        key if off.contains(&key) => Where::Off,
        key if more.contains(&key) => Where::More,
        key if front.contains(&key) => Where::Front,
        _ => one.usual,
    };
    let entries = whole(kept, kind);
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
    all.into_iter().map(|one| (one.clone(), of(one))).collect()
}

fn write(menus: &mut Value, kind: &str, all: &[(Entry, Where)]) {
    let of = |place: Where| -> Vec<&str> {
        let some = all
            .iter()
            .filter(|(one, now)| *now == place && one.usual != place);
        some.map(|(one, _)| &*one.key).collect()
    };
    let order: Vec<&str> = all.iter().map(|(one, _)| &*one.key).collect();
    let own = menus[kind]["own"].clone();
    let mut kept = json!({});
    if own.as_array().is_some_and(|own| !own.is_empty()) {
        kept["own"] = own;
    }
    let usual = whole(&kept, kind);
    if !order.iter().copied().eq(usual.iter().map(|one| &*one.key)) {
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

/// Something of the person, in sight. False when there are as many as it
/// takes, or it is there.
pub(crate) fn add(
    menus: &mut Value,
    kind: &str,
    (id, what): (&str, &str),
    [name, path]: [&str; 2],
) -> bool {
    let own = owned(&menus[kind]);
    let there = |one: &Entry| one.own.as_ref().is_some_and(|(_, own)| own == path);
    if own.len() >= OWN || path.is_empty() || own.iter().any(there) || entries(kind).is_empty() {
        return false;
    }
    if !menus.is_object() {
        *menus = json!({});
    }
    let mut all = menus[kind]["own"].as_array().cloned().unwrap_or_default();
    let name: String = name.trim().chars().take(60).collect();
    all.push(json!({ "id": format!("own-{id}"), "kind": what, "name": name, "path": path }));
    if !menus[kind].is_object() {
        menus[kind] = json!({});
    }
    menus[kind]["own"] = all.into();
    true
}

/// What the person put there goes.
pub(crate) fn remove(menus: &mut Value, kind: &str, key: &str) {
    if let Some(own) = menus[kind]["own"].as_array_mut() {
        own.retain(|one| one["id"] != key);
    }
    let all = shape(menus, kind);
    write(menus, kind, &all);
}

/// Where to begin from: only what is used the most, as it comes, or all in
/// sight. What the person put there stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Start {
    Short,
    Usual,
    Whole,
}

fn of_start(one: &Entry, start: Start) -> Where {
    const FEW: [&str; 9] = [
        "open", "song", "sound", "close", "add", "search", "settings", "addApp", "edit",
    ];
    match start {
        Start::Usual => one.usual,
        Start::Whole => Where::Front,
        _ if one.own.is_some() || FEW.contains(&&*one.key) => Where::Front,
        Start::Short => Where::More,
    }
}

pub(crate) fn begin(menus: &mut Value, kind: &str, start: Start) {
    let all: Vec<_> = whole(&menus[kind], kind)
        .into_iter()
        .map(|one| {
            let place = of_start(&one, start);
            (one, place)
        })
        .collect();
    write(menus, kind, &all);
}

/// Which of those it is now, if it is one.
pub(crate) fn start_of(menus: &Value, kind: &str) -> Option<Start> {
    let now = shape(menus, kind);
    let usual = whole(&menus[kind], kind);
    let same = now
        .iter()
        .map(|(one, _)| &one.key)
        .eq(usual.iter().map(|one| &one.key));
    let is = |start: &Start| {
        now.iter()
            .all(|(one, place)| *place == of_start(one, *start))
    };
    let mut all = [Start::Usual, Start::Short, Start::Whole].into_iter();
    all.find(is).filter(|_| same)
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
/// before it. And whether something waits a step away. `opens` makes what the
/// person put there.
pub(crate) fn arrange<T>(
    cfg: &Config,
    kind: &str,
    mut all: Vec<(&'static str, T)>,
    place: Where,
    opens: impl Fn(&Entry) -> Option<T>,
) -> (Vec<(bool, T)>, bool) {
    let mut out = Vec::new();
    let mut last = None;
    let mut waits = false;
    for (entry, now) in shape(&cfg.menus, kind) {
        let (own, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|(key, _)| *key == entry.key);
        all = rest;
        let own = own.into_iter().map(|(_, one)| one).chain(opens(&entry));
        let own: Vec<T> = own.collect();
        waits |= now == Where::More && !own.is_empty();
        if now != place {
            continue;
        }
        for one in own {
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

    fn keys(menus: &Value, place: Where) -> Vec<String> {
        let all = shape(menus, "app").into_iter();
        all.filter(|(_, now)| *now == place)
            .map(|(one, _)| one.key.into_owned())
            .collect()
    }

    #[test]
    fn it_is_as_it_comes_until_it_is_changed_and_can_go_back() {
        let mut menus = json!({});
        assert_eq!(keys(&menus, Where::Front)[..3], ["open", "song", "sound"]);
        assert!(
            keys(&menus, Where::More).contains(&"remove".to_string()) && !changed(&menus, "app")
        );
        put(&mut menus, "app", "remove", Where::Front);
        put(&mut menus, "app", "song", Where::Off);
        assert_eq!(keys(&menus, Where::Off), ["song"]);
        assert_eq!(keys(&menus, Where::Front).last().unwrap(), "remove");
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
        let all: Vec<String> = shape(&menus, "app")
            .into_iter()
            .map(|(one, _)| one.key.into_owned())
            .collect();
        assert_eq!(all.len(), APP.len());
        assert_eq!(all[..4], ["remove", "group", "dock", "open"]);
    }

    #[test]
    fn what_there_is_goes_in_its_place_with_a_line_between_parts() {
        let mut cfg = Config::default();
        let there = || vec![("remove", 'r'), ("open", 'o'), ("close", 'c'), ("new", 'n')];
        let (front, waits) = arrange(&cfg, "app", there(), Where::Front, |_| None);
        assert_eq!(front, [(false, 'o'), (true, 'n'), (false, 'c')]);
        assert!(waits);
        let mut menus = cfg.menus.clone();
        put(&mut menus, "app", "remove", Where::Off);
        cfg.menus = menus;
        let (more, waits) = arrange(&cfg, "app", there(), Where::More, |_| None);
        assert!(more.is_empty() && !waits);
    }

    #[test]
    fn what_the_person_puts_there_is_theirs_to_move_and_to_take_out() {
        let mut menus = Value::Null;
        let site = ["My web", "https://example.com"];
        assert!(add(&mut menus, "app", ("1", "web"), site));
        assert!(!add(&mut menus, "app", ("2", "web"), site), "it is there");
        let front = keys(&menus, Where::Front);
        let at = |key: &str| front.iter().position(|one| one == key);
        assert_eq!(at("own-1"), at("recents").map(|at| at + 1), "{front:?}");
        step(&mut menus, "app", "own-1", true);
        put(&mut menus, "app", "song", Where::Off);
        assert_eq!(menus["app"]["own"][0]["name"], "My web");
        begin(&mut menus, "app", Start::Short);
        assert_eq!(
            keys(&menus, Where::Front),
            ["open", "song", "sound", "own-1", "close"]
        );
        assert_eq!(start_of(&menus, "app"), Some(Start::Short));
        begin(&mut menus, "app", Start::Whole);
        assert!(keys(&menus, Where::More).is_empty());
        assert_eq!(start_of(&menus, "app"), Some(Start::Whole));
        begin(&mut menus, "app", Start::Usual);
        let cfg = Config {
            menus: menus.clone(),
            ..Config::default()
        };
        let opens = |one: &Entry| one.own.is_some().then_some('w');
        let (front, _) = arrange(&cfg, "app", vec![("open", 'o')], Where::Front, opens);
        assert_eq!(front, [(false, 'o'), (true, 'w')]);
        remove(&mut menus, "app", "own-1");
        assert_eq!(menus, json!({}));
        for nth in 0..9 {
            let path = format!("C:/{nth}");
            let added = add(&mut menus, "dock", (&nth.to_string(), "file"), ["x", &path]);
            assert_eq!(added, nth < OWN);
        }
    }
}
