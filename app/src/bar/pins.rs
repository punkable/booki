//! Changing what is pinned: the same rules the pages have (src/pins.js).
use crate::config::PinnedApp;

/// All the widgets together, seen as if they were a group.
pub(crate) const HUB: &str = "__widgets";

/// Where a pin was, to put it back.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Place {
    group: Option<String>,
    after: Option<String>,
    index: usize,
}

pub(crate) fn find<'a>(pins: &'a [PinnedApp], id: &str) -> Option<&'a PinnedApp> {
    pins.iter().find_map(|pin| {
        (pin.id == id)
            .then_some(pin)
            .or_else(|| find(&pin.children, id))
    })
}
pub(crate) fn find_mut<'a>(pins: &'a mut [PinnedApp], id: &str) -> Option<&'a mut PinnedApp> {
    for pin in pins {
        if pin.id == id {
            return Some(pin);
        }
        if let Some(child) = find_mut(&mut pin.children, id) {
            return Some(child);
        }
    }
    None
}
/// The group a pin lives in, if it does.
pub(crate) fn group_of<'a>(pins: &'a [PinnedApp], id: &str) -> Option<&'a PinnedApp> {
    pins.iter()
        .find(|pin| pin.children.iter().any(|child| child.id == id))
}

pub(crate) fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static MORE: AtomicU32 = AtomicU32::new(0);
    let more = MORE.fetch_add(1, Ordering::Relaxed);
    format!("p{:x}{more:x}", crate::clock::now_ms())
}

/// Whether it can live in a group.
pub(crate) fn joins(kind: &str) -> bool {
    matches!(kind, "app" | "widget" | "folder" | "action")
}

pub(crate) fn remove(pins: &mut Vec<PinnedApp>, id: &str) -> Option<(PinnedApp, Place)> {
    let group = group_of(pins, id).map(|group| group.id.clone());
    let row = match &group {
        Some(group) => &mut find_mut(pins, group)?.children,
        None => pins,
    };
    let index = row.iter().position(|pin| pin.id == id)?;
    let after = index.checked_sub(1).map(|before| row[before].id.clone());
    let place = Place {
        group,
        after,
        index,
    };
    Some((row.remove(index), place))
}

/// Back where it was, or as near as there is now.
pub(crate) fn put_back(pins: &mut Vec<PinnedApp>, pin: PinnedApp, place: &Place) {
    if find(pins, &pin.id).is_some() {
        return;
    }
    let group = place.group.as_ref();
    let group = group.filter(|id| pins.iter().any(|pin| pin.id == **id && pin.kind == "group"));
    let row = match group.cloned() {
        Some(id) => match find_mut(pins, &id) {
            Some(group) => &mut group.children,
            None => return,
        },
        None => pins,
    };
    let at = match &place.after {
        None => 0,
        Some(after) => row
            .iter()
            .position(|pin| pin.id == *after)
            .map_or(place.index.min(row.len()), |at| at + 1),
    };
    row.insert(at, pin);
}

/// Two pins become a group, or one goes into the group that is there.
pub(crate) fn merge(pins: &mut Vec<PinnedApp>, from: &str, into: &str, name: &str) -> bool {
    let kind = |id: &str| {
        pins.iter()
            .find(|pin| pin.id == id)
            .map(|pin| pin.kind.clone())
    };
    let (Some(a), Some(b)) = (kind(from), kind(into)) else {
        return false;
    };
    if from == into || !joins(&a) || matches!(b.as_str(), "separator" | "trash") {
        return false;
    }
    let Some(at) = pins.iter().position(|pin| pin.id == from) else {
        return false;
    };
    let moved = pins.remove(at);
    let Some(target) = pins.iter_mut().find(|pin| pin.id == into) else {
        return false;
    };
    if b == "group" {
        target.children.push(moved);
    } else {
        let first = std::mem::take(target);
        *target = PinnedApp {
            id: new_id(),
            name: name.into(),
            kind: "group".into(),
            children: vec![first, moved],
            ..Default::default()
        };
    }
    true
}

/// Out of its group, onto the bar beside it.
pub(crate) fn take_out(pins: &mut Vec<PinnedApp>, id: &str) -> bool {
    let Some(at) = pins
        .iter()
        .position(|pin| pin.children.iter().any(|child| child.id == id))
    else {
        return false;
    };
    let children = &mut pins[at].children;
    let Some(index) = children.iter().position(|child| child.id == id) else {
        return false;
    };
    let child = children.remove(index);
    pins.insert(at + 1, child);
    true
}

pub(crate) fn ungroup(pins: &mut Vec<PinnedApp>, id: &str) -> bool {
    let Some(at) = pins
        .iter()
        .position(|pin| pin.id == id && pin.kind == "group")
    else {
        return false;
    };
    let children = std::mem::take(&mut pins[at].children);
    pins.splice(at..=at, children);
    true
}

/// What is being brought to the bar from elsewhere in Windows.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Load {
    /// Something an app may open.
    #[default]
    Files,
    /// Programs, or their shortcuts.
    Programs,
    Folders,
}

pub(crate) fn load_of(paths: &[String], is_folder: impl Fn(&str) -> bool) -> Load {
    const PROGRAMS: [&str; 6] = [".exe", ".lnk", ".url", ".appref-ms", ".bat", ".cmd"];
    let program = |path: &String| {
        let path = path.to_lowercase();
        PROGRAMS.iter().any(|end| path.ends_with(end))
    };
    let program = |path: &String| program(path) || crate::programs::package_id(path).is_some();
    if paths.is_empty() {
        Load::Files
    } else if paths.iter().all(|path| is_folder(path)) {
        Load::Folders
    } else if paths.iter().all(|path| program(path) || is_folder(path)) {
        Load::Programs
    } else {
        Load::Files
    }
}

/// Whether what is let go right on this app makes a group with it instead of
/// being opened with it: nobody opens a program with another one, and few
/// apps open a folder.
pub(crate) fn goes_together(load: Load, app: &PinnedApp) -> bool {
    const EDITORS: [&str; 11] = [
        "visual studio",
        "code",
        "vscodium",
        "cursor",
        "windsurf",
        "zed",
        "sublime",
        "notepad++",
        "intellij",
        "webstorm",
        "pycharm",
    ];
    let names = [
        app.name.to_lowercase(),
        name_of_file(&app.path).to_lowercase(),
    ];
    let edits = |name: &String| {
        EDITORS.iter().any(|editor| {
            name.strip_prefix(editor)
                .is_some_and(|rest| !rest.starts_with(char::is_alphabetic))
        })
    };
    match load {
        Load::Files => false,
        Load::Programs => true,
        Load::Folders => !names.iter().any(edits),
    }
}

/// "C:\\Apps\\Notes.exe" → "Notes".
pub(crate) fn name_of_file(path: &str) -> String {
    let path = path.trim_end_matches(['\\', '/']);
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match file.rsplit_once('.') {
        Some((name, end))
            if ["exe", "lnk", "bat", "cmd"].contains(&end.to_lowercase().as_str()) =>
        {
            name.into()
        }
        _ => file.into(),
    }
}

/// One more, at the end of the bar or of a group.
pub(crate) fn add(
    pins: &mut Vec<PinnedApp>,
    group: Option<&str>,
    name: &str,
    path: &str,
    kind: &str,
) -> String {
    let id = new_id();
    let pin = PinnedApp {
        id: id.clone(),
        name: name.into(),
        path: path.into(),
        kind: kind.into(),
        ..Default::default()
    };
    let row = match group.map(|id| find_mut(pins, id).map(|group| &mut group.children)) {
        Some(Some(children)) => children,
        Some(None) => return id,
        None => pins,
    };
    row.push(pin);
    id
}

/// The one that opens the same, by what each path starts.
pub(crate) fn same(
    pins: &[PinnedApp],
    path: &str,
    known: &std::collections::HashMap<String, String>,
) -> Option<String> {
    let key = |path: &str| {
        let plain = path.replace('\\', "/").to_lowercase();
        let plain = plain.trim_end_matches('/').to_string();
        known.get(path).cloned().unwrap_or(plain)
    };
    let wanted = key(path);
    pins.iter().find_map(|pin| {
        let opens = matches!(pin.kind.as_str(), "app" | "folder") && !pin.path.is_empty();
        let own = opens && pin.args.is_empty() && key(&pin.path) == wanted;
        own.then(|| pin.id.clone())
            .or_else(|| same(&pin.children, path, known))
    })
}

/// On the bar, right after another one.
pub(crate) fn after(pins: &mut Vec<PinnedApp>, id: &str, other: &str) {
    let row = group_of(pins, other).map_or(other.to_string(), |group| group.id.clone());
    let next = pins.iter().position(|pin| pin.id == row);
    let next = next
        .and_then(|at| pins.get(at + 1))
        .map(|pin| pin.id.clone());
    if next.as_deref() != Some(id) {
        place(pins, id, None, next.as_deref());
    }
}

pub(crate) fn separator_after(pins: &mut Vec<PinnedApp>, id: &str) {
    let at = pins
        .iter()
        .position(|pin| pin.id == id)
        .map_or(pins.len(), |at| at + 1);
    let line = PinnedApp {
        id: new_id(),
        kind: "separator".into(),
        ..Default::default()
    };
    pins.insert(at, line);
}

/// Before the rest of its group: it is the one that is seen best.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn first(pins: &mut Vec<PinnedApp>, id: &str) {
    let Some(group) = group_of(pins, id) else {
        return;
    };
    let (group, head) = (group.id.clone(), group.children[0].id.clone());
    place(pins, id, Some(&group), Some(&head));
}

/// Before another one of the bar or of a group; at its end when none is named.
pub(crate) fn place(
    pins: &mut Vec<PinnedApp>,
    id: &str,
    group: Option<&str>,
    before: Option<&str>,
) -> bool {
    if before == Some(id) || group == Some(id) {
        return false;
    }
    let Some(kind) = find(pins, id).map(|pin| pin.kind.clone()) else {
        return false;
    };
    if let Some(group) = group {
        let there = pins
            .iter()
            .any(|pin| pin.id == group && pin.kind == "group");
        if !joins(&kind) || !there {
            return false;
        }
    }
    let Some((pin, _)) = remove(pins, id) else {
        return false;
    };
    let row = match group {
        Some(group) => match find_mut(pins, group) {
            Some(group) => &mut group.children,
            None => return false,
        },
        None => pins,
    };
    let at = before.and_then(|before| row.iter().position(|pin| pin.id == before));
    row.insert(at.unwrap_or(row.len()), pin);
    true
}

/// One value of a pin's look; null takes it away.
pub(crate) fn style(pins: &mut [PinnedApp], id: &str, key: &str, value: serde_json::Value) {
    let Some(pin) = find_mut(pins, id) else {
        return;
    };
    let mut all = match pin.style.take() {
        Some(serde_json::Value::Object(all)) => all,
        _ => serde_json::Map::new(),
    };
    if value.is_null() {
        all.remove(key);
    } else {
        all.insert(key.into(), value);
    }
    pin.style = (!all.is_empty()).then_some(serde_json::Value::Object(all));
}

/// Pins that were taken away, where they were: `{ pin, groupId, index }`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn return_all(pins: &mut Vec<PinnedApp>, places: &[serde_json::Value]) {
    let mut places: Vec<_> = places.iter().collect();
    places.sort_by_key(|place| place["index"].as_u64().unwrap_or(0));
    for place in places {
        let Ok(mut pin) = serde_json::from_value::<PinnedApp>(place["pin"].clone()) else {
            continue;
        };
        if find(pins, &pin.id).is_some() {
            continue;
        }
        // It was asked for: it does not leave by itself again.
        pin.keep = true;
        let group = place["groupId"].as_str().unwrap_or("");
        let row = match pins.iter().position(|one| one.id == group) {
            Some(at) if !group.is_empty() => &mut pins[at].children,
            _ => &mut *pins,
        };
        let at = place["index"].as_u64().unwrap_or(0) as usize;
        row.insert(at.min(row.len()), pin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pins(text: &str) -> Vec<PinnedApp> {
        // "a g(b c) s|" : a pin, a group with two, a separator.
        let pin = |id: &str, kind: &str| PinnedApp {
            id: id.into(),
            kind: kind.into(),
            ..Default::default()
        };
        let mut all: Vec<PinnedApp> = Vec::new();
        let mut inside = false;
        for word in text
            .replace('(', " ( ")
            .replace(')', " ) ")
            .split_whitespace()
        {
            match word {
                "(" => {
                    inside = true;
                    if let Some(last) = all.last_mut() {
                        last.kind = "group".into();
                    }
                }
                ")" => inside = false,
                id => {
                    let kind = if id.ends_with('|') {
                        "separator"
                    } else {
                        "app"
                    };
                    let one = pin(id, kind);
                    match all.last_mut().filter(|_| inside) {
                        Some(group) => group.children.push(one),
                        None => all.push(one),
                    }
                }
            }
        }
        all
    }
    fn text(pins: &[PinnedApp]) -> String {
        let one = |pin: &PinnedApp| match pin.kind.as_str() {
            "group" => format!(
                "{}({})",
                if pin.id.len() > 3 { "new" } else { &pin.id },
                text(&pin.children)
            ),
            _ => pin.id.clone(),
        };
        pins.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn programs_and_folders_make_a_group_with_an_app_and_are_not_opened_with_it() {
        let of = |paths: &[&str]| {
            let paths: Vec<_> = paths.iter().map(|path| path.to_string()).collect();
            load_of(&paths, |path| path.ends_with("folder"))
        };
        assert_eq!(of(&["C:/a.LNK", "C:/b.exe"]), Load::Programs);
        assert_eq!(of(&["C:/a folder"]), Load::Folders);
        assert_eq!(of(&["C:/a folder", "C:/b.exe"]), Load::Programs);
        assert_eq!(of(&["C:/a.txt", "C:/b.exe"]), Load::Files);
        assert_eq!(of(&["shell:AppsFolder\\Some.App!App"]), Load::Programs);
        assert_eq!(of(&[]), Load::Files);
        let app = |name: &str| PinnedApp {
            name: name.into(),
            kind: "app".into(),
            ..Default::default()
        };
        assert!(goes_together(Load::Programs, &app("Visual Studio Code")));
        assert!(!goes_together(Load::Folders, &app("Visual Studio Code")));
        assert!(goes_together(Load::Folders, &app("Chrome")));
        assert!(goes_together(Load::Folders, &app("Codec Player")));
        assert!(!goes_together(Load::Files, &app("Chrome")));
    }

    #[test]
    fn what_was_taken_off_goes_back_where_it_was() {
        let mut all = pins("a g(b c) d");
        let (c, place) = remove(&mut all, "c").unwrap();
        assert_eq!(text(&all), "a g(b) d");
        put_back(&mut all, c.clone(), &place);
        put_back(&mut all, c.clone(), &place);
        assert_eq!(text(&all), "a g(b c) d", "and only once");
        let (a, first) = remove(&mut all, "a").unwrap();
        put_back(&mut all, a, &first);
        assert_eq!(text(&all), "a g(b c) d");
        // Its group is gone meanwhile: onto the bar.
        let (c, place) = remove(&mut all, "c").unwrap();
        remove(&mut all, "g");
        put_back(&mut all, c, &place);
        assert_eq!(text(&all), "a c d");
    }

    #[test]
    fn two_make_a_group_and_a_group_takes_one_more() {
        let mut all = pins("a b s| g(c)");
        assert!(merge(&mut all, "a", "b", "New"));
        assert_eq!(text(&all), "new(b a) s| g(c)");
        assert!(!merge(&mut all, "s|", "g", "New"));
        assert!(!merge(&mut all, "g", "s|", "New"));
        let mut all = pins("a g(c)");
        assert!(merge(&mut all, "a", "g", "New"));
        assert_eq!(text(&all), "g(c a)");
    }

    #[test]
    fn members_come_out_beside_it_and_a_group_can_be_undone() {
        let mut all = pins("a g(b c) d");
        assert!(take_out(&mut all, "b"));
        assert_eq!(text(&all), "a g(c) b d");
        assert!(ungroup(&mut all, "g"));
        assert_eq!(text(&all), "a c b d");
        assert!(!ungroup(&mut all, "a"));
    }

    #[test]
    fn a_pin_can_be_put_before_another_in_a_group_or_on_the_bar() {
        let mut all = pins("a g(b c) d");
        assert!(place(&mut all, "d", Some("g"), Some("c")));
        assert_eq!(text(&all), "a g(b d c)");
        assert!(place(&mut all, "c", None, Some("a")));
        assert_eq!(text(&all), "c a g(b d)");
        assert!(place(&mut all, "a", None, None));
        assert_eq!(text(&all), "c g(b d) a");
        assert!(!place(&mut all, "g", Some("g"), None));
        assert!(!place(&mut all, "a", Some("c"), None), "it is not a group");
    }

    #[test]
    fn a_file_gives_its_name_and_goes_where_it_is_told() {
        assert_eq!(name_of_file("C:\\Apps\\Notes.EXE"), "Notes");
        assert_eq!(name_of_file("C:\\My.Files\\"), "My.Files");
        let mut all = pins("a g(b)");
        add(&mut all, Some("g"), "Notes", "C:\\Notes.exe", "app");
        add(&mut all, Some("gone"), "x", "", "app");
        assert_eq!(all[1].children[1].name, "Notes");
        let id = all[1].children[1].id.clone();
        let mut known = std::collections::HashMap::new();
        assert_eq!(same(&all, "c:/notes.exe", &known), Some(id.clone()));
        assert_eq!(same(&all, "C:\\Notes.lnk", &known), None);
        for path in ["C:\\Notes.lnk", "C:\\Notes.exe"] {
            known.insert(path.into(), "notes".into());
        }
        assert_eq!(same(&all, "C:\\Notes.lnk", &known), Some(id));
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn a_style_comes_and_goes_leaving_the_rest() {
        let mut all = pins("a");
        style(&mut all, "a", "openAll", json!(true));
        style(&mut all, "a", "color", json!("#fff"));
        style(&mut all, "a", "openAll", json!(null));
        assert_eq!(all[0].style, Some(json!({ "color": "#fff" })));
        style(&mut all, "a", "color", json!(null));
        assert_eq!(all[0].style, None);
    }

    #[test]
    fn what_was_taken_away_goes_back_where_it_was() {
        let pin = |id: &str, kind: &str| PinnedApp {
            id: id.into(),
            kind: kind.into(),
            ..Default::default()
        };
        let mut pins = vec![pin("a", "app"), pin("g", "group")];
        let places = serde_json::json!([
            { "pin": pin("late", "app"), "index": 9 },
            { "pin": pin("b", "app"), "index": 1 },
            { "pin": pin("in", "app"), "index": 0, "groupId": "g" },
            { "pin": pin("a", "app"), "index": 0 }
        ]);
        return_all(&mut pins, places.as_array().unwrap());
        let ids: Vec<&str> = pins.iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "g", "late"]);
        assert_eq!(pins[2].children[0].id, "in");
        assert!(pins[1].keep);
    }
}
