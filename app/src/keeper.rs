//! Copies of the settings that follow them on their own: the profile in use and
//! the backup in a synced folder. One thread, asleep until something changes,
//! that waits for a pause so a burst of slider steps writes each file once.
use crate::carry::{self, Lock};
use crate::{config, profile_store, profiles, sealed, snapshot, win};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::Mutex;
use std::time::Duration;

/// The automatic copy inside the chosen folder, shut with a password; the one
/// that was there before it is kept aside. Up to 2.2.3 it was not shut.
const SHUT: &str = "Booki backup.booki";
const BEFORE: &str = "Booki backup before.booki";
const PLAIN: &str = "Booki backup.json";
const PAUSE: Duration = Duration::from_secs(4);

pub(crate) fn start() {
    let changes = config::changes();
    std::thread::spawn(move || {
        while changes.recv().is_ok() {
            settle(&changes, PAUSE);
            keep();
        }
    });
}

/// Swallow further changes until there has been none for `pause`.
fn settle(changes: &Receiver<()>, pause: Duration) {
    while changes.recv_timeout(pause).is_ok() {}
}

fn keep() {
    {
        let _guard = profile_store::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let live = config::snapshot();
        if let Err(error) = profile_store::keep(&profiles::profiles_dir(), &live) {
            log::warn!("Profile not updated: {error}");
        }
    }
    if let Err(error) = copy(&How::Waits) {
        log::warn!("the automatic copy was not written: {error}");
    }
}

/// How the automatic copy is made.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum How {
    /// It has no password yet: nothing is written.
    #[default]
    Waits,
    /// As a version before this one began it: anybody can read it.
    Plain,
    Shut(Lock),
}
// Serialise folder and password changes with the delayed backup writer.
static BACKUP: Mutex<()> = Mutex::new(());
static HOW: Mutex<Option<How>> = Mutex::new(None);

fn kept() -> PathBuf {
    config::config_dir().join("backup-lock.json")
}
pub(crate) fn how() -> How {
    let mut how = HOW.lock().unwrap_or_else(|e| e.into_inner());
    how.get_or_insert_with(|| {
        let read = sealed::read(&kept());
        let known = read.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        known.unwrap_or_else(|| {
            // Who had a copy before there were passwords goes on having it.
            let folder = config::snapshot().backup_folder.clone();
            let old = !kept().exists() && Path::new(&folder).join(PLAIN).is_file();
            if old {
                How::Plain
            } else {
                How::Waits
            }
        })
    })
    .clone()
}
fn set(new: How) -> Result<(), String> {
    let bytes = serde_json::to_vec(&new).map_err(|e| e.to_string())?;
    sealed::write(&kept(), &bytes)?;
    *HOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
    Ok(())
}

/// Another folder was chosen: what is there may be of another PC, and is not
/// written over before there is a password.
pub(crate) fn moved() -> Result<(), String> {
    let _guard = BACKUP.lock().map_err(|e| e.to_string())?;
    match how() {
        How::Shut(_) => Ok(()),
        _ => set(How::Waits),
    }
}

/// From now on it is shut with this password, and written right now.
pub(crate) fn lock(password: &str) -> Result<(), String> {
    let folder = folder().ok_or("the folder is not there")?;
    let lock = Lock::new(password, win::chance()?).ok_or("the password could not be used")?;
    let _guard = BACKUP.lock().map_err(|e| e.to_string())?;
    if crate::keeper::folder().as_ref() != Some(&folder) {
        return Err("The backup folder changed".into());
    }
    let before = how();
    put_aside(&folder, &lock, &before)?;
    set(How::Shut(lock))?;
    if let Err(error) = copy_to(&folder, &before) {
        set(before)?;
        return Err(error);
    }
    if before == How::Plain {
        snapshot::remove(&folder.join(PLAIN))?;
    }
    Ok(())
}

/// A copy that was not made with this password nor the last is not ours to
/// write over.
fn put_aside(folder: &Path, new: &Lock, before: &How) -> Result<(), String> {
    let there = folder.join(SHUT);
    let file = match std::fs::read(&there) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let last = matches!(before, How::Shut(lock) if lock.shut(&file));
    if last || new.shut(&file) {
        return Ok(());
    }
    let previous = folder.join(BEFORE);
    if previous.try_exists().map_err(|e| e.to_string())? {
        return Err("Move the previous backup to a safe place first".into());
    }
    std::fs::rename(&there, previous).map_err(|e| e.to_string())
}

fn folder() -> Option<PathBuf> {
    let folder = PathBuf::from(&config::snapshot().backup_folder);
    (folder.is_absolute() && folder.is_dir()).then_some(folder)
}

/// `before`: how the last one was made, if that was changed just now.
fn copy(before: &How) -> Result<(), String> {
    let _guard = BACKUP.lock().map_err(|e| e.to_string())?;
    let Some(folder) = folder() else {
        return Ok(());
    };
    copy_to(&folder, before)
}

fn copy_to(folder: &Path, before: &How) -> Result<(), String> {
    let live = config::snapshot();
    match how() {
        How::Waits => Ok(()),
        // Leave legacy files intact for recovery, but never append new personal data.
        How::Plain => Ok(()),
        How::Shut(lock) => {
            put_aside(folder, &lock, before)?;
            let file = carry::copy(&live, &lock, win::chance()?)?;
            snapshot::write_bytes(&folder.join(SHUT), &file)
        }
    }
}

/// A copy that was made on this PC opens without asking.
pub(crate) fn open(file: &[u8]) -> Option<serde_json::Value> {
    match how() {
        How::Shut(lock) if lock.shut(file) => carry::read_kept(file, &lock).ok(),
        _ => None,
    }
}

/// The backup file in the chosen folder, when there is one to restore.
pub(crate) async fn backup_file(folder: String) -> Option<String> {
    crate::util::blocking(move || {
        let folder = Path::new(&folder);
        let mut all = [SHUT, PLAIN].map(|name| folder.join(name)).into_iter();
        let found = all.find(|path| folder.is_absolute() && path.is_file());
        found.map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_of_another_pc_is_kept_aside_and_ours_is_written_over() {
        let folder = std::env::temp_dir().join(format!("booki-copy-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [ours, theirs] = [[1; 16], [2; 16]].map(|salt| Lock::new("word", salt).unwrap());
        let write = |lock: &Lock| {
            let file = carry::copy(&config::Config::default(), lock, [9; 12]).unwrap();
            std::fs::write(folder.join(SHUT), file).unwrap();
        };
        let aside = || folder.join(BEFORE).exists();
        put_aside(&folder, &ours, &How::Waits).unwrap();
        assert!(!aside(), "there was none");
        write(&ours);
        put_aside(&folder, &ours, &How::Waits).unwrap();
        put_aside(&folder, &theirs, &How::Shut(ours.clone())).unwrap();
        assert!(!aside() && folder.join(SHUT).exists());
        write(&theirs);
        put_aside(&folder, &ours, &How::Waits).unwrap();
        assert!(aside() && !folder.join(SHUT).exists());
        write(&theirs);
        assert!(put_aside(&folder, &ours, &How::Waits).is_err());
        assert!(aside() && folder.join(SHUT).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
