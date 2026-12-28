//! What is changed of the dock and of its settings, to go back to how it was
//! before any of it. What a widget keeps while it is used (its tasks, its
//! notes, its time) is no change of the dock: it is not written down here, and
//! going back leaves it as it is.
use crate::activity::{self, Entry};
use crate::config::{self, Config};
use serde_json::{Map, Value};
use std::time::Duration;

/// Several changes in a row are one, once nothing else happens for this long.
const CALM: Duration = Duration::from_millis(2500);
/// Trying several sizes of the same is one change too.
const SAME_MS: i64 = 5 * 60_000;

/// What says nothing of how the dock is.
const INSIDE: [&str; 16] = [
    "revision",
    "seenVersion",
    "settingsRev",
    "settingsIntroSeen",
    "onboarded",
    "lastProfile",
    "autoSaved",
    "ignoredUpdates",
    "ignoredAppSuggestions",
    "skippedUpdate",
    "pluginTerms",
    "mediaTools",
    "looks",
    "autostart",
    "aiHelp",
    "appNotices",
];
/// What a widget keeps while it is used.
const LIVE: [&str; 9] = [
    "tasks",
    "endsAt",
    "remaining",
    "minutes",
    "note",
    "notes",
    "activeNote",
    "rest",
    "rounds",
];

fn bare(pin: &Value) -> Value {
    let mut pin = pin.clone();
    if let Some(style) = pin.get_mut("style").and_then(Value::as_object_mut) {
        style.retain(|key, _| !LIVE.contains(&key.as_str()));
        if style.is_empty() {
            pin["style"] = Value::Null;
        }
    }
    let kept = pin["children"].as_array().into_iter().flatten();
    let kept: Vec<Value> = kept.map(bare).collect();
    if !kept.is_empty() {
        pin["children"] = kept.into();
    }
    pin
}

fn flat(pins: &Value) -> Vec<&Value> {
    let all = pins.as_array().into_iter().flatten();
    all.flat_map(|pin| std::iter::once(pin).chain(pin["children"].as_array().into_iter().flatten()))
        .collect()
}
fn with_id<'a>(pins: &'a Value, id: &Value) -> Option<&'a Value> {
    flat(pins).into_iter().find(|pin| pin["id"] == *id)
}

/// The pins as they were: of the ones that are still there, without what they
/// keep; the ones that went, whole.
fn kept(before: &Value, now: &Value) -> Value {
    let one = |pin: &Value| match with_id(now, &pin["id"]) {
        Some(_) => bare(pin),
        None => pin.clone(),
    };
    let all = before.as_array().into_iter().flatten().map(|pin| {
        let mut own = one(pin);
        if let Some(children) = pin["children"].as_array() {
            own["children"] = children.iter().map(one).collect();
        }
        own
    });
    all.collect()
}

/// Those pins again, each with what it keeps now.
fn again(kept: &Value, now: &Value) -> Value {
    let one = |pin: &Value| {
        let mut pin = pin.clone();
        let live = with_id(now, &pin["id"]).and_then(|own| own["style"].as_object());
        for (key, value) in live.into_iter().flatten() {
            if LIVE.contains(&key.as_str()) {
                if !pin["style"].is_object() {
                    pin["style"] = Value::Object(Map::new());
                }
                pin["style"][key] = value.clone();
            }
        }
        pin
    };
    let all = kept.as_array().into_iter().flatten().map(|pin| {
        let mut own = one(pin);
        if let Some(children) = pin["children"].as_array() {
            own["children"] = children.iter().map(one).collect();
        }
        own
    });
    all.collect()
}

/// What came to the dock and what left it, by their names.
fn moved(before: &Value, now: &Value) -> String {
    let names = |from: &Value, there: &Value, sign: char| -> Option<String> {
        let new = flat(from)
            .into_iter()
            .filter(|pin| pin["kind"] != "separator" && with_id(there, &pin["id"]).is_none());
        let names: Vec<&str> = new
            .filter_map(|pin| pin["name"].as_str())
            .filter(|name| !name.is_empty())
            .take(4)
            .collect();
        (!names.is_empty()).then(|| format!("{sign} {}", names.join(", ")))
    };
    let all = [names(now, before, '+'), names(before, now, '−')];
    all.into_iter().flatten().collect::<Vec<_>>().join("  ")
}

/// What is another way: its keys, how it was and a word of it.
fn differs(before: &Value, now: &Value) -> Option<(Vec<String>, Value, String)> {
    let mut old = Map::new();
    for (key, value) in now.as_object()? {
        let was = &before[key];
        let same = if key == "pinned" {
            let all = |pins: &Value| -> Vec<Value> {
                pins.as_array().into_iter().flatten().map(bare).collect()
            };
            all(was) == all(value)
        } else {
            was == value
        };
        if !same && !INSIDE.contains(&key.as_str()) {
            let was = match key.as_str() {
                "pinned" => kept(was, value),
                _ => was.clone(),
            };
            old.insert(key.clone(), was);
        }
    }
    let keys: Vec<String> = old.keys().cloned().collect();
    let detail = match keys.as_slice() {
        [] => return None,
        _ if old.contains_key("pinned") => moved(&before["pinned"], &now["pinned"]),
        [key] => match (&before[key], &now[key]) {
            (Value::Number(was), Value::Number(is)) => format!("{was} → {is}"),
            (_, Value::Bool(on)) => if *on { "on" } else { "off" }.into(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    Some((keys, old.into(), detail))
}

fn json(cfg: &Config) -> Value {
    serde_json::to_value(cfg).unwrap_or_default()
}

/// One more, or the last one again: `true` when it is written in the last one.
fn joins(last: Option<&Entry>, keys: &[String], now: i64) -> bool {
    last.is_some_and(|last| {
        last.kind == "set" && !last.undone && last.names == keys && now - last.at < SAME_MS
    }) && !keys.iter().any(|key| key == "pinned")
}

fn note(before: &Config, now: &Config) {
    if before.last_profile != now.last_profile && !before.last_profile.is_empty() {
        // Another dock is put on: what was done in this one stays in it.
        let name = now.last_profile.clone();
        let old = Value::String(before.last_profile.clone());
        return activity::write("profile", vec![name], String::new(), old, |_, _| false);
    }
    let Some((keys, old, detail)) = differs(&json(before), &json(now)) else {
        return;
    };
    if keys == ["theme"] && crate::rules::wore(&now.theme) {
        return; // nobody chose it: the rule is what is told
    }
    let same = keys.clone();
    activity::write("set", keys, detail, old, move |last, at| {
        joins(last, &same, at)
    });
}

/// Whether what was before these can be gone back to: a change of another
/// profile is of another dock.
pub(crate) fn reaches(since: &[Entry]) -> bool {
    since.iter().all(|one| one.kind != "profile")
}

/// How it all was before that change: every one after it is taken back too.
fn before(all: &[Entry], id: i64, live: &Value) -> Option<Value> {
    let end = all.iter().position(|one| one.id == id)?;
    if !reaches(&all[..end]) {
        return None;
    }
    let mut next = live.clone();
    // The newest first.
    for one in all[..=end].iter().filter(|one| one.kind == "set") {
        for (key, value) in one.before.as_object()? {
            next[key] = value.clone();
        }
    }
    next["pinned"] = again(&next["pinned"], &live["pinned"]);
    Some(next)
}

/// Go back to how it was before that change.
pub(crate) fn go_back(id: i64) -> Result<(), String> {
    let all = activity::all();
    let one = all.iter().find(|one| one.id == id);
    let one = one.ok_or("it is not there")?;
    if let ("profile", Some(name)) = (one.kind.as_str(), one.before.as_str()) {
        crate::auto_profile::by_hand();
        return crate::profiles::switch_to(name, None).map(|_| ());
    }
    let live = config::load();
    let next = before(&all, id, &json(&live)).ok_or("it is not known")?;
    let next: Config = serde_json::from_value(next).map_err(|e| e.to_string())?;
    crate::settings_file::apply_config_snapshot(next).map(|_| ())
}

pub(crate) fn start() {
    let changes = config::changes();
    crate::util::quietly(move || {
        let mut last = config::snapshot();
        while changes.recv().is_ok() {
            while changes.recv_timeout(CALM).is_ok() {}
            let now = config::snapshot();
            if now.uses("activity") && last.uses("activity") {
                note(&last, &now);
            }
            last = now;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg(size: u32, pins: Value) -> Value {
        let mut all = super::json(&Config::default());
        all["iconSize"] = size.into();
        let pins: Vec<crate::config::PinnedApp> = serde_json::from_value(pins).unwrap();
        all["pinned"] = serde_json::to_value(pins).unwrap();
        all
    }
    fn app(id: &str) -> Value {
        json!({ "id": id, "name": id.to_uppercase(), "path": format!("C:/{id}.exe") })
    }
    fn notes(text: &str) -> Value {
        json!({ "id": "n", "kind": "widget", "widget": "notes", "name": "Notes", "style": { "note": text, "span": 2 } })
    }
    fn entry(id: i64, before: Value) -> Entry {
        let entry = json!({ "id": id, "at": id, "kind": "set", "names": ["x"], "before": before });
        serde_json::from_value(entry).unwrap()
    }

    #[test]
    fn a_change_says_what_it_was_and_what_is_written_in_a_note_is_none() {
        let one = cfg(48, json!([app("a"), notes("milk")]));
        assert!(differs(&one, &cfg(48, json!([app("a"), notes("bread")]))).is_none());
        let (keys, old, says) = differs(&one, &cfg(56, json!([app("a"), notes("bread")]))).unwrap();
        assert_eq!(
            (keys.as_slice(), says.as_str()),
            (&["iconSize".to_string()][..], "48 → 56")
        );
        assert_eq!(old, json!({ "iconSize": 48 }));
        let two = cfg(48, json!([app("b"), notes("bread")]));
        let (_, old, says) = differs(&one, &two).unwrap();
        assert_eq!(says, "+ B  − A");
        // What is private stays out of what is written down.
        assert!(!old.to_string().contains("milk"));
        let (_, old, _) = differs(&one, &cfg(48, json!([app("a")]))).unwrap();
        assert!(
            old.to_string().contains("milk"),
            "one that goes, goes whole"
        );
    }

    #[test]
    fn going_back_takes_back_all_that_came_after_and_keeps_the_notes() {
        let first = cfg(48, json!([app("a"), notes("milk")]));
        let second = cfg(56, json!([app("a"), notes("milk")]));
        let third = cfg(56, json!([app("b"), notes("bread")]));
        let all = [
            entry(2, differs(&second, &third).unwrap().1),
            entry(1, differs(&first, &second).unwrap().1),
        ];
        let back = before(&all, 1, &third).unwrap();
        assert_eq!(back["iconSize"], 48);
        assert_eq!(back["pinned"][0]["id"], "a");
        assert_eq!(
            back["pinned"][1]["style"],
            json!({ "note": "bread", "span": 2 })
        );
        let one = before(&all, 2, &third).unwrap();
        assert_eq!(
            (&one["iconSize"], &one["pinned"][0]["id"]),
            (&json!(56), &json!("a"))
        );
        assert!(before(&all, 9, &third).is_none());
        let mut other = entry(3, json!("Work"));
        other.kind = "profile".into();
        let crossed = [other, all[0].clone(), all[1].clone()];
        assert!(
            before(&crossed, 1, &third).is_none(),
            "it is of another dock"
        );
    }

    #[test]
    fn trying_several_sizes_is_one_change() {
        let mut last = entry(1, json!({ "iconSize": 48 }));
        last.names = vec!["iconSize".into()];
        let keys = ["iconSize".to_string()];
        assert!(joins(Some(&last), &keys, 1000));
        assert!(!joins(Some(&last), &keys, 1000 + SAME_MS));
        assert!(!joins(Some(&last), &["spacing".to_string()], 1000));
        assert!(!joins(None, &keys, 1000));
    }
}
