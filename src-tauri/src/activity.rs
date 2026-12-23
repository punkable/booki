//! What Booki did by itself, for whoever wants to look: an app that left the
//! dock because it was uninstalled, updates that were found, notices held back
//! while someone was busy. None of it is worth an interruption; all of it can
//! be read later in Settings, and undone when that makes sense.
use crate::{clock, config, snapshot, util};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

const MOST: usize = 60;
const KEEP_MS: i64 = 21 * 86_400_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    #[serde(default)]
    pub id: i64,
    /// When, in milliseconds since 1970.
    #[serde(default)]
    pub at: i64,
    /// "gone", "updates" or "held"; the page writes the sentence.
    pub kind: String,
    /// The names it is about.
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub detail: String,
    /// The pins it took away and where they were, to put them back.
    #[serde(default)]
    pub pins: Vec<serde_json::Value>,
    #[serde(default)]
    pub undone: bool,
}

/// The newest first. The same thing said again only moves to the top.
fn add(list: &mut Vec<Entry>, mut entry: Entry, now: i64) {
    entry.at = now;
    entry.id = now.max(list.iter().map(|e| e.id).max().unwrap_or(0) + 1);
    if entry.pins.is_empty() {
        list.retain(|e| e.kind != entry.kind || e.names != entry.names || !e.pins.is_empty());
    }
    list.insert(0, entry);
    list.retain(|e| now - e.at < KEEP_MS);
    list.truncate(MOST);
}

fn file() -> PathBuf {
    config::config_dir().join("activity.json")
}

static LIST: Mutex<Option<Vec<Entry>>> = Mutex::new(None);

fn with<T>(app: Option<&AppHandle>, act: impl FnOnce(&mut Vec<Entry>) -> T) -> T {
    let mut slot = LIST.lock().unwrap_or_else(|e| e.into_inner());
    let list = slot.get_or_insert_with(|| {
        std::fs::read(file())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    });
    let out = act(list);
    if let Some(app) = app {
        if let Ok(bytes) = serde_json::to_vec(list) {
            let _ = snapshot::write_bytes(&file(), &bytes);
        }
        let _ = app.emit("booki://activity-changed", &*list);
    }
    out
}

/// Written down by Booki itself.
pub(crate) fn note(
    app: &AppHandle,
    kind: &str,
    names: Vec<String>,
    detail: String,
    pins: Vec<serde_json::Value>,
) {
    let entry = Entry {
        id: 0,
        at: 0,
        kind: kind.into(),
        names,
        detail,
        pins,
        undone: false,
    };
    with(Some(app), |list| add(list, entry, clock::now_ms()));
}

#[tauri::command]
pub(crate) async fn activity_list() -> Vec<Entry> {
    util::blocking(|| with(None, |list| list.clone()))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn activity_add(app: AppHandle, entry: Entry) -> Result<(), String> {
    if entry.kind.len() > 32 || entry.names.len() > 64 || entry.pins.len() > 64 {
        return Err("too much for one entry".into());
    }
    util::blocking(move || with(Some(&app), |list| add(list, entry, clock::now_ms()))).await
}

/// It was undone: it stays in the list, without the button.
#[tauri::command]
pub(crate) async fn activity_undone(app: AppHandle, id: i64) -> Result<(), String> {
    util::blocking(move || {
        with(Some(&app), |list| {
            if let Some(entry) = list.iter_mut().find(|entry| entry.id == id) {
                entry.undone = true;
                entry.pins.clear();
            }
        })
    })
    .await
}

#[tauri::command]
pub(crate) async fn activity_clear(app: AppHandle) -> Result<(), String> {
    util::blocking(move || with(Some(&app), Vec::clear)).await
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
