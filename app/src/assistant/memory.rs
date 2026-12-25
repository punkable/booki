//! What the Assistant remembers from one talk to the next: a few things the
//! person said they like, and what kind of app each one is. It stays on this
//! PC, encrypted for its user, and every line of it can be read and taken out
//! in Settings.
use crate::{config, snapshot, win};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// It goes with every question: a short list is a cheap one.
const MOST: usize = 12;
const LONG: usize = 140;
const APPS: usize = 400;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Memory {
    /// In the person's words, or nearly; the oldest first.
    pub(crate) likes: Vec<String>,
    /// What an app starts → "games", "media"…
    pub(super) kinds: BTreeMap<String, String>,
}

impl Memory {
    /// True when there is something new in it.
    fn learn(&mut self, likes: &[String]) -> bool {
        let before = self.likes.clone();
        for like in likes {
            let like: String = like.split_whitespace().collect::<Vec<_>>().join(" ");
            let like: String = like.chars().take(LONG).collect();
            if like.chars().count() < 4 || super::tells_a_secret(&like) {
                continue;
            }
            let same = |one: &String| one.to_lowercase() == like.to_lowercase();
            if !self.likes.iter().any(same) {
                self.likes.push(like);
            }
        }
        let over = self.likes.len().saturating_sub(MOST);
        self.likes.drain(..over);
        self.likes != before
    }

    fn unlearn(&mut self, likes: &[String]) -> bool {
        let before = self.likes.len();
        let gone = |one: &String| likes.iter().any(|like| like.trim() == one);
        self.likes.retain(|one| !gone(one));
        self.likes.len() != before
    }

    fn sort(&mut self, kinds: impl Iterator<Item = (String, &'static str)>) -> bool {
        let before = self.kinds.clone();
        for (key, kind) in kinds {
            if !key.is_empty() && (self.kinds.len() < APPS || self.kinds.contains_key(&key)) {
                self.kinds.insert(key, kind.into());
            }
        }
        self.kinds != before
    }
}

static KNOWN: Mutex<Option<Memory>> = Mutex::new(None);

fn file() -> std::path::PathBuf {
    config::config_dir().join("assistant.dat")
}

pub(crate) fn read() -> Memory {
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known
        .get_or_insert_with(|| {
            let kept = std::fs::read(file()).ok();
            let open = kept.and_then(|kept| win::unprotect_data(&kept));
            let kept: Option<Memory> = open.and_then(|open| serde_json::from_slice(&open).ok());
            let mut kept = kept.unwrap_or_default();
            let kinds = std::mem::take(&mut kept.kinds).into_iter();
            kept.kinds = kinds
                .map(|(key, kind)| (crate::app_shelf::key_now(&key), kind))
                .collect();
            kept
        })
        .clone()
}

fn change(edit: impl FnOnce(&mut Memory) -> bool) {
    let mut now = read();
    if !edit(&mut now) {
        return;
    }
    let shut = serde_json::to_vec(&now).ok();
    let shut = shut.and_then(|open| win::protect_data(&open));
    let kept = shut.ok_or("it could not be encrypted".to_string());
    if let Err(error) = kept.and_then(|shut| snapshot::write_bytes(&file(), &shut)) {
        log::warn!("the Assistant's memory was not kept: {error}");
    }
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
}

pub(super) fn learn(likes: &[String], gone: &[String]) {
    if !likes.is_empty() || !gone.is_empty() {
        change(|all| {
            let less = all.unlearn(gone);
            all.learn(likes) || less
        });
    }
}
pub(super) fn sort(kinds: Vec<(String, &'static str)>) {
    if !kinds.is_empty() {
        change(|all| all.sort(kinds.into_iter()));
    }
}
/// One line of it, taken out by the person.
pub(crate) fn drop_like(like: &str) {
    change(|all| all.unlearn(&[like.to_string()]));
}
pub(crate) fn clear() {
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Memory::default());
    let _ = std::fs::remove_file(file());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_a_short_list_and_no_secret() {
        let mut all = Memory::default();
        let says = |text: &str| vec![text.to_string()];
        assert!(all.learn(&says("  Games   at the end ")));
        assert!(!all.learn(&says("games at the end")), "it knew");
        assert!(!all.learn(&says("my key is oc_sk_0123456789abcdefghij")));
        assert!(!all.learn(&says("ok")));
        for at in 0..20 {
            all.learn(&says(&format!("thing number {at}")));
        }
        assert_eq!(all.likes.len(), MOST);
        assert_eq!(all.likes.last().unwrap(), "thing number 19");
        assert!(all.unlearn(&says("thing number 19")));
        assert!(all.sort([("a.exe".to_string(), "media")].into_iter()));
        assert!(!all.sort([("a.exe".to_string(), "media")].into_iter()));
    }
}
