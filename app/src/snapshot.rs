//! Durable JSON snapshots. A failed write leaves the previous snapshot usable.
use std::{fs, io::Write, path::Path, sync::Mutex};
// Independent destinations should not wait on a busy sync folder.
static WRITE_LOCKS: [Mutex<()>; 32] = [const { Mutex::new(()) }; 32];

pub(crate) fn remove(path: &Path) -> Result<(), String> {
    keep_trying(|| fs::remove_file(path)).or_else(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Ok(())
        } else {
            Err(e.to_string())
        }
    })
}

/// How long each new try waits: a third of a second in all.
const TRIES: [u64; 6] = [0, 10, 25, 50, 100, 150];

/// Put `temp` in the place of `path`. On Windows this is refused while another
/// program has the old file open, which antivirus and sync tools do for an
/// instant after every write; only a refusal that lasts is an error.
pub fn replace(temp: &Path, path: &Path) -> std::io::Result<()> {
    keep_trying(|| fs::rename(temp, path))
}

fn keep_trying(mut act: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut last = Ok(());
    for wait in TRIES {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        last = act();
        let busy = last.as_ref().is_err_and(|error| {
            // 32 and 33: someone else is using the file.
            error.kind() == std::io::ErrorKind::PermissionDenied
                || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)))
        });
        if !busy {
            break;
        }
    }
    last
}

pub fn write(path: &Path, text: &str) -> Result<(), String> {
    write_bytes(path, text.as_bytes())
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    path.to_string_lossy().to_lowercase().hash(&mut hash);
    let lock = &WRITE_LOCKS[hash.finish() as usize % WRITE_LOCKS.len()];
    let _guard = lock.lock().map_err(|e| e.to_string())?;
    let parent = path.parent().ok_or("snapshot has no parent")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .ok_or("snapshot has no name")?
        .to_string_lossy();
    let temp = parent.join(format!("{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        replace(&temp, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_file_in_use_for_an_instant_is_not_an_error() {
        let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let mut calls = 0;
        let result = keep_trying(|| {
            calls += 1;
            if calls < 3 {
                Err(denied())
            } else {
                Ok(())
            }
        });
        assert!(result.is_ok() && calls == 3);
        // Anything else is said at once, and a refusal that lasts is too.
        calls = 0;
        let missing = keep_trying(|| {
            calls += 1;
            Err(std::io::ErrorKind::NotFound.into())
        });
        assert!(missing.is_err() && calls == 1);
        assert!(keep_trying(|| Err(denied())).is_err());
    }

    #[test]
    fn replacement_is_complete_and_failed_destination_keeps_previous_snapshot() {
        let dir = std::env::temp_dir().join(format!("booki-snapshot-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("Work.json");
        write(&file, "first").unwrap();
        write(&file, "second").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "second");
        assert!(write(&file.join("blocked.json"), "invalid").is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "second");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
