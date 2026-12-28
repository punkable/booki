//! What Booki learns and remembers of the person, encrypted on their disk for
//! their Windows user: another one, or the disk in another PC, reads nothing.
//! What a version before this one left as it was is sealed when Booki starts.
use crate::{clipboard_storage, config, snapshot, win};
use std::path::Path;

/// The files that tell something of the person. The settings, with the dock,
/// the notes and the tasks, are sealed by who writes them.
const PERSONAL: [&str; 14] = [
    "activity.json",
    "app-usage.json",
    "assistant-before.json",
    "brain.json",
    "devices.json",
    "file-tray.json",
    "foresight.json",
    "habits.json",
    "rules-on.json",
    "launcher-picks.json",
    "notch-manners.json",
    "opencode-plan.json",
    "review.json",
    "sorted.json",
];
const MARKS: [&[u8]; 2] = [b"booki-dpapi-v1\n", b"booki-json-v1\n"];

pub(crate) fn is_sealed(bytes: &[u8]) -> bool {
    MARKS.iter().any(|mark| bytes.starts_with(mark))
}

/// None when it is not there, is damaged or belongs to another user.
pub(crate) fn read(path: &Path) -> Option<Vec<u8>> {
    open(std::fs::read(path).ok()?)
}

/// The bytes of a file as they were before they were sealed, or as they are.
pub(crate) fn open(kept: Vec<u8>) -> Option<Vec<u8>> {
    if is_sealed(&kept) {
        clipboard_storage::open(&kept, win::unprotect_data)
    } else {
        Some(kept)
    }
}

/// Verify before replacing either the settings or their last good copy.
pub(crate) fn shut(open: &[u8]) -> Result<Vec<u8>, String> {
    let shut = clipboard_storage::payload(open, win::protect_data(open), cfg!(windows));
    verified(open, shut.ok(), |bytes| {
        clipboard_storage::open(bytes, win::unprotect_data)
    })
}

fn verified(
    open: &[u8],
    candidate: Option<Vec<u8>>,
    read: impl FnOnce(&[u8]) -> Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    candidate
        .filter(|bytes| read(bytes).as_deref() == Some(open))
        .ok_or_else(|| "Settings protection unavailable".to_string())
}

/// Seal one that a version before this left open. Who else writes it waits.
pub(crate) fn seal(path: &Path) {
    let Ok(kept) = std::fs::read(path) else {
        return;
    };
    if kept.is_empty() || is_sealed(&kept) {
        return;
    }
    if let Err(error) = shut(&kept).and_then(|bytes| snapshot::write_bytes(path, &bytes)) {
        log::warn!("Settings migration failed: {error}");
    }
}

/// It is written encrypted or not at all. What was there and could not be
/// opened is left beside it: it may be opened another day.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() && read(path).is_none() {
        std::fs::rename(path, path.with_extension("unread")).map_err(|e| e.to_string())?;
    }
    clipboard_storage::payload(bytes, win::protect_data(bytes), cfg!(windows))
        .map_err(|_| "it could not be encrypted".to_string())
        .and_then(|shut| snapshot::write_bytes(path, &shut))
}

/// Seal what is still open. Done once: afterwards there is nothing to do.
pub(crate) fn seal_all() {
    let folder = config::config_dir();
    for name in PERSONAL {
        let path = folder.join(name);
        let Ok(kept) = std::fs::read(&path) else {
            continue;
        };
        if kept.is_empty() || is_sealed(&kept) {
            continue;
        }
        if let Err(error) = write(&path, &kept) {
            log::warn!("{name} was not encrypted: {error}");
        }
    }
    config::seal();
    crate::profile_store::seal(&folder.join("profiles"));
    // The copies of before each update, and those of a file that was damaged.
    let copies = std::fs::read_dir(folder.join("update-backups"));
    for copy in copies.into_iter().flatten().flatten() {
        seal_folder(&copy.path());
        seal_folder(&copy.path().join("profiles"));
    }
    for one in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        if one.file_name().to_string_lossy().contains(".corrupt-") {
            seal(&one.path());
        }
    }
}

/// Every settings file right in a folder.
pub(crate) fn seal_folder(folder: &Path) {
    for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = one.path();
        let known = path
            .extension()
            .is_some_and(|end| end == "json" || end == "bak");
        if known && path.is_file() {
            seal(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_protection_never_returns_plain_settings() {
        assert!(super::verified(b"notes", None, |_| None).is_err());
        assert!(super::verified(b"notes", Some(vec![1]), |_| Some(vec![2])).is_err());
        assert_eq!(
            super::verified(b"notes", Some(vec![1]), |_| Some(b"notes".to_vec())).unwrap(),
            [1]
        );
    }
    #[test]
    fn a_folder_of_settings_is_sealed_and_says_the_same() {
        let folder = std::env::temp_dir().join(format!("booki-seals-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["work.json", "work.bak", "notes.txt"] {
            std::fs::write(folder.join(name), r#"{"pinned":[]}"#).unwrap();
        }
        for _ in 0..2 {
            seal_folder(&folder);
            for name in ["work.json", "work.bak"] {
                let path = folder.join(name);
                assert!(is_sealed(&std::fs::read(&path).unwrap()), "{name}");
                assert_eq!(read(&path).unwrap(), br#"{"pinned":[]}"#);
            }
        }
        let other = std::fs::read(folder.join("notes.txt")).unwrap();
        assert!(!is_sealed(&other), "only what is ours");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn what_was_open_is_read_and_what_is_written_is_shut() {
        let folder = std::env::temp_dir().join(format!("booki-sealed-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("habits.json");
        let says = br#"{"app":"private"}"#;
        std::fs::write(&path, says).unwrap();
        assert_eq!(
            read(&path).as_deref(),
            Some(says.as_slice()),
            "as it was before"
        );
        write(&path, says).unwrap();
        let kept = std::fs::read(&path).unwrap();
        assert!(is_sealed(&kept));
        if cfg!(windows) {
            assert!(!kept.windows(7).any(|part| part == b"private"));
        }
        assert_eq!(read(&path).as_deref(), Some(says.as_slice()));
        std::fs::write(&path, b"booki-dpapi-v1\nof somebody else").unwrap();
        if cfg!(windows) {
            assert_eq!(read(&path), None);
        }
        assert_eq!(read(&folder.join("nothing")), None);
        write(&path, says).unwrap();
        assert_eq!(read(&path).as_deref(), Some(says.as_slice()));
        let kept = path.with_extension("unread").exists();
        assert_eq!(kept, cfg!(windows), "what could not be read is not lost");
        let _ = std::fs::remove_dir_all(folder);
    }
}
