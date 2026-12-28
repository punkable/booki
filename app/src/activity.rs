//! What Booki did by itself, for whoever wants to look: an app that left the
//! dock because it was uninstalled, updates that were found, notices held back
//! while someone was busy. None of it is worth an interruption; all of it can
//! be read later in Settings, and undone when that makes sense.
use crate::{clock, config, util};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

const MOST: usize = 60;
/// How many changes can be gone back to.
const BACK: usize = 40;
const KEEP_MS: i64 = 21 * 86_400_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    #[serde(default)]
    pub id: i64,
    /// When, in milliseconds since 1970.
    #[serde(default)]
    pub at: i64,
    /// "gone", "updates", "held", "rule", "set" or "profile"; Settings write the
    /// sentence.
    pub kind: String,
    /// The names it is about.
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub detail: String,
    /// The pins it took away and where they were, to put them back.
    #[serde(default)]
    pub pins: Vec<serde_json::Value>,
    /// How it was before a change of the person: each setting, or the profile
    /// that was on.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub before: serde_json::Value,
    #[serde(default)]
    pub undone: bool,
}

/// The newest first. The same thing said again only moves to the top.
fn add(list: &mut Vec<Entry>, mut entry: Entry, now: i64) {
    entry.at = now;
    entry.id = now.max(list.iter().map(|e| e.id).max().unwrap_or(0) + 1);
    if entry.pins.is_empty() && entry.before.is_null() {
        list.retain(|e| e.kind != entry.kind || e.names != entry.names || !e.pins.is_empty());
    }
    list.insert(0, entry);
    list.retain(|e| now - e.at < KEEP_MS);
    list.truncate(MOST);
    // Only the last ones can be gone back to: a dock is not small.
    for old in list.iter_mut().skip(BACK) {
        old.before = serde_json::Value::Null;
    }
}

fn file() -> PathBuf {
    config::config_dir().join("activity.json")
}

static LIST: Mutex<Option<Vec<Entry>>> = Mutex::new(None);

fn with<T>(act: impl FnOnce(&mut Vec<Entry>) -> T) -> T {
    let mut slot = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let list = slot.get_or_insert_with(|| {
        crate::sealed::read(&file())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    });
    act(list)
}
/// And keep it.
fn change(act: impl FnOnce(&mut Vec<Entry>)) {
    with(|list| {
        act(list);
        if let Ok(bytes) = serde_json::to_vec(list) {
            let _ = crate::sealed::write(&file(), &bytes);
        }
    });
}

/// Written down by Booki itself.
pub(crate) fn note(kind: &str, names: Vec<String>, detail: String, pins: Vec<serde_json::Value>) {
    let entry = Entry {
        id: 0,
        at: 0,
        kind: kind.into(),
        names,
        detail,
        pins,
        before: serde_json::Value::Null,
        undone: false,
    };
    change(|list| add(list, entry, clock::now_ms()));
}
/// A change of the person, and how it was. It may be more of the last one,
/// that then keeps how it was before that.
pub(crate) fn write(
    kind: &str,
    names: Vec<String>,
    detail: String,
    before: serde_json::Value,
    joins: impl FnOnce(Option<&Entry>, i64) -> bool,
) {
    let now = clock::now_ms();
    change(|list| {
        if joins(list.first(), now) {
            let first = list[0].detail.split(" → ").next().unwrap_or("").to_string();
            let last = detail.rsplit(" → ").next().unwrap_or("").to_string();
            list[0].at = now;
            list[0].detail = match detail.contains(" → ") {
                true => format!("{first} → {last}"),
                false => detail,
            };
            // It is as it was: nothing changed.
            if first == last && list[0].detail.contains(" → ") {
                list.remove(0);
            }
            return;
        }
        let entry = Entry {
            id: 0,
            at: 0,
            kind: kind.into(),
            names,
            detail,
            pins: Vec::new(),
            before,
            undone: false,
        };
        add(list, entry, now);
    });
}
pub(crate) fn all() -> Vec<Entry> {
    with(|list| list.clone())
}
pub(crate) async fn activity_list() -> Vec<Entry> {
    util::blocking(|| with(|list| list.clone()))
        .await
        .unwrap_or_default()
}
/// It was undone: it stays in the list, without the button.
pub(crate) async fn activity_undone(id: i64) -> Result<(), String> {
    util::blocking(move || {
        change(|list| {
            if let Some(entry) = list.iter_mut().find(|entry| entry.id == id) {
                entry.undone = true;
                entry.pins.clear();
            }
        })
    })
    .await
}
pub(crate) async fn activity_clear() -> Result<(), String> {
    util::blocking(move || change(Vec::clear)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: &str, name: &str, pins: usize) -> Entry {
        Entry {
            id: 0,
            at: 0,
            kind: kind.into(),
            names: vec![name.into()],
            detail: String::new(),
            pins: vec![serde_json::json!({}); pins],
            before: serde_json::Value::Null,
            undone: false,
        }
    }

    #[test]
    fn the_newest_goes_first_and_a_repeat_does_not_pile_up() {
        let mut list = Vec::new();
        add(&mut list, entry("updates", "", 0), 1_000);
        add(&mut list, entry("gone", "Figma", 1), 1_000);
        add(&mut list, entry("updates", "", 0), 2_000);
        // Each removal can be undone apart, so those are all kept.
        add(&mut list, entry("gone", "Figma", 1), 3_000);
        let brief: Vec<_> = list.iter().map(|e| (e.kind.as_str(), e.at)).collect();
        assert_eq!(
            brief,
            [("gone", 3_000), ("updates", 2_000), ("gone", 1_000)]
        );
        let ids: std::collections::HashSet<_> = list.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), 3);
        add(&mut list, entry("held", "x", 0), 3_000 + KEEP_MS);
        assert_eq!(list.len(), 1, "three weeks are enough");
    }
}
