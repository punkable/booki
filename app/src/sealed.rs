//! What Booki learns and remembers of the person, encrypted on their disk for
//! their Windows user: another one, or the disk in another PC, reads nothing.
//! What a version before this one left as it was is sealed when Booki starts.
use crate::{clipboard_storage, config, snapshot, win};
use std::path::Path;

/// The files that tell something of the person. Not the settings themselves,
/// that they can carry to another PC.
const PERSONAL: [&str; 10] = [
    "activity.json",
    "app-usage.json",
    "assistant-before.json",
    "devices.json",
    "file-tray.json",
    "foresight.json",
    "habits.json",
    "launcher-picks.json",
    "notch-manners.json",
    "opencode-plan.json",
];
const MARKS: [&[u8]; 2] = [b"booki-dpapi-v1\n", b"booki-json-v1\n"];

pub(crate) fn is_sealed(bytes: &[u8]) -> bool {
    MARKS.iter().any(|mark| bytes.starts_with(mark))
}

/// None when it is not there, is damaged or belongs to another user.
pub(crate) fn read(path: &Path) -> Option<Vec<u8>> {
    let kept = std::fs::read(path).ok()?;
    if is_sealed(&kept) {
        clipboard_storage::open(&kept, win::unprotect_data)
    } else {
        Some(kept)
    }
}

/// It is written encrypted or not at all. What was there and could not be
/// opened is left beside it: it may be opened another day.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() && read(path).is_none() {
        let _ = std::fs::rename(path, path.with_extension("unread"));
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
