//! One memory for all that Booki learns by itself: what is used and when, what
//! comes after what, what is opened together, what is meant by a few letters
//! and when the notch is welcome. There were five files that knew nothing of
//! each other; now what one part learns serves the others, it is encrypted for
//! the person's Windows user, and it is forgotten at once and whole.
//!
//! Names of programs, days and hours: never a title, a file or an address.
use crate::bar::{Later, Picks};
use crate::usage::UsedApp;
use crate::{config, foresight, habits, notch_manners, sealed};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Brain {
    /// What comes next, and how often that was right.
    pub(crate) next: foresight::Memory,
    pub(crate) habits: habits::Habits,
    pub(crate) notch: notch_manners::Habits,
    /// What is meant by a few letters in the launcher.
    pub(crate) picks: Picks,
    /// What was opened from Booki itself.
    pub(crate) launched: Vec<UsedApp>,
    /// What was asked for at an hour that has not come.
    pub(crate) laters: Vec<Later>,
}

/// Where each part was kept until 2.3.
const BEFORE: [&str; 5] = [
    "foresight.json",
    "habits.json",
    "notch-manners.json",
    "launcher-picks.json",
    "app-usage.json",
];
/// Several things are learned within a moment of each other: one writing.
const SOON: Duration = Duration::from_secs(3);

static ALL: Mutex<Option<Brain>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static WRITING: Mutex<()> = Mutex::new(());

fn file() -> PathBuf {
    config::config_dir().join("brain.json")
}

/// What was learned before there was one memory. A part that cannot be read
/// begins anew; the others stay.
fn joined(read: impl Fn(&str) -> Option<Vec<u8>>) -> Brain {
    fn part<T: DeserializeOwned + Default>(bytes: Option<Vec<u8>>) -> T {
        bytes
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    Brain {
        next: part(read(BEFORE[0])),
        habits: part(read(BEFORE[1])),
        notch: part(read(BEFORE[2])),
        picks: part(read(BEFORE[3])),
        launched: part(read(BEFORE[4])),
        laters: Vec::new(),
    }
}

fn with<T>(work: impl FnOnce(&mut Brain) -> T) -> T {
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    work(all.get_or_insert_with(|| {
        if let Some(kept) = sealed::read(&file()) {
            return serde_json::from_slice(&kept).unwrap_or_default();
        }
        let folder = config::config_dir();
        let one = joined(|name| sealed::read(&folder.join(name)));
        if BEFORE.iter().any(|name| folder.join(name).exists()) {
            soon();
        }
        one
    }))
}

pub(crate) fn read<T>(look: impl FnOnce(&Brain) -> T) -> T {
    with(|all| look(all))
}

/// `edit` says whether there is something new to keep.
pub(crate) fn change(edit: impl FnOnce(&mut Brain) -> bool) {
    if with(edit) {
        soon();
    }
}

fn soon() {
    if !CHANGED.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            std::thread::sleep(SOON);
            keep();
        });
    }
}

/// Write what is new, if there is. Also when Booki ends.
pub(crate) fn keep() {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if !CHANGED.swap(false, Ordering::AcqRel) {
        return;
    }
    let Ok(bytes) = read(serde_json::to_vec) else {
        return;
    };
    if let Err(error) = sealed::write(&file(), &bytes) {
        log::warn!("what was learned was not kept: {error}");
        return;
    }
    // It is all in one place now.
    for name in BEFORE {
        let _ = std::fs::remove_file(config::config_dir().join(name));
    }
}

/// All of it, at once.
pub(crate) fn forget() {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    CHANGED.store(false, Ordering::Release);
    *ALL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Brain::default());
    let _ = std::fs::remove_file(file());
    for name in BEFORE {
        let _ = std::fs::remove_file(config::config_dir().join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_files_become_one_and_a_bad_one_loses_only_itself() {
        let one = joined(|name| {
            let text = match name {
                "foresight.json" => r#"{"used":{"mail":{"100":512}},"after":{},"never":["old"]}"#,
                "habits.json" => "not what it was",
                "notch-manners.json" => r#"{"code/free":{"score":0.5,"times":3,"day":100}}"#,
                "launcher-picks.json" => r#"[["ca",[["c:/calc.exe",2.0]]]]"#,
                "app-usage.json" => {
                    r#"[{"name":"A","path":"C:/a.exe","runs":2,"focus_ms":0,"last_used":5}]"#
                }
                _ => return None,
            };
            Some(text.as_bytes().to_vec())
        });
        assert_eq!(one.next.days_used().of("mail"), 1);
        assert_eq!((one.notch.len(), one.launched.len()), (1, 1));
        // And as it is kept it comes back the same.
        let kept = serde_json::to_vec(&one).unwrap();
        let again: Brain = serde_json::from_slice(&kept).unwrap();
        assert_eq!(serde_json::to_vec(&again).unwrap(), kept);
        assert!(serde_json::to_string(&one).unwrap().contains("calc.exe"));
    }

    #[test]
    fn one_from_an_older_booki_lacks_parts_and_is_read() {
        let one: Brain = serde_json::from_str(r#"{"next":{"used":{}}}"#).unwrap();
        assert!(one.launched.is_empty() && one.notch.is_empty());
    }
}
