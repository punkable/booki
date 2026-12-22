//! Copies of the settings that follow them on their own: the profile in use and
//! the backup in a synced folder. One thread, asleep until something changes,
//! that waits for a pause so a burst of slider steps writes each file once.
use crate::{config, profile_store, profiles, snapshot};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// The automatic backup's file inside the chosen folder.
const BACKUP_FILE: &str = "Booki backup.json";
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
            log::warn!("Profile {} not updated: {error}", live.last_profile);
        }
    }
    let live = config::snapshot();
    let folder = Path::new(&live.backup_folder);
    if folder.is_absolute() && folder.is_dir() {
        if let Ok(text) = serde_json::to_string_pretty(&*live) {
            let _ = snapshot::write(&folder.join(BACKUP_FILE), &text);
        }
    }
}

/// The backup file in the chosen folder, when there is one to restore.
#[tauri::command]
pub(crate) async fn backup_file(folder: String) -> Option<String> {
    crate::util::blocking(move || {
        let path: PathBuf = Path::new(&folder).join(BACKUP_FILE);
        (Path::new(&folder).is_absolute() && path.is_file())
            .then(|| path.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}
