//! The notch's tray: files left on it for a while, to drag out again later.
//! Only their paths are kept; the files stay where they are.
use crate::{config, snapshot, util};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

pub(crate) const MAX: usize = 40;

/// None until the saved list has been read.
static TRAY: Mutex<Option<Vec<String>>> = Mutex::new(None);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct TrayFile {
    path: String,
    name: String,
    folder: bool,
}

fn store() -> PathBuf {
    config::config_dir().join("file-tray.json")
}

fn describe(path: &str) -> TrayFile {
    let at = Path::new(path);
    TrayFile {
        path: path.to_string(),
        name: at
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string()),
        folder: at.is_dir(),
    }
}

/// The list with `new` first, each path once, no longer than the tray holds.
fn merged(old: &[String], new: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in new.into_iter().chain(old.iter().cloned()) {
        if !out.iter().any(|seen| seen.eq_ignore_ascii_case(&path)) {
            out.push(path);
        }
    }
    out.truncate(MAX);
    out
}

/// Change the tray and tell the notch. A file that was moved or deleted
/// meanwhile leaves it by itself.
fn change(app: Option<&AppHandle>, edit: impl FnOnce(Vec<String>) -> Vec<String>) -> Vec<TrayFile> {
    let mut slot = TRAY.lock().unwrap_or_else(|e| e.into_inner());
    let before = slot.clone().unwrap_or_else(|| {
        std::fs::read(store())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    });
    let mut now = edit(before.clone());
    now.retain(|path| Path::new(path).exists());
    if now != before {
        let saved = if now.is_empty() {
            let _ = std::fs::remove_file(store());
            Ok(())
        } else {
            serde_json::to_string(&now)
                .map_err(|e| e.to_string())
                .and_then(|text| snapshot::write(&store(), &text))
        };
        if let Err(error) = saved {
            log::warn!("The notch tray could not be saved: {error}");
        }
    }
    let files: Vec<TrayFile> = now.iter().map(|path| describe(path)).collect();
    let changed = now != before;
    *slot = Some(now);
    if let (true, Some(app)) = (changed, app) {
        let _ = app.emit("booki://tray-changed", files.clone());
    }
    files
}

#[tauri::command]
pub(crate) async fn tray_files() -> Result<Vec<TrayFile>, String> {
    util::blocking(|| change(None, |files| files)).await
}

#[tauri::command]
pub(crate) async fn tray_add(app: AppHandle, paths: Vec<String>) -> Result<Vec<TrayFile>, String> {
    util::blocking(move || {
        let absolute = paths
            .into_iter()
            .filter(|path| Path::new(path).is_absolute())
            .collect();
        change(Some(&app), |old| merged(&old, absolute))
    })
    .await
}

/// Take these out; the files themselves are not touched.
#[tauri::command]
pub(crate) async fn tray_remove(
    app: AppHandle,
    paths: Vec<String>,
) -> Result<Vec<TrayFile>, String> {
    util::blocking(move || {
        change(Some(&app), |mut files| {
            files.retain(|path| !paths.contains(path));
            files
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_files_go_first_and_nothing_is_kept_twice() {
        let old = vec!["C:\\a.txt".to_string(), "C:\\b.txt".to_string()];
        let now = merged(&old, vec!["c:\\B.txt".into(), "C:\\c.txt".into()]);
        assert_eq!(now, ["c:\\B.txt", "C:\\c.txt", "C:\\a.txt"]);
    }

    #[test]
    fn the_tray_has_a_limit_and_drops_the_oldest() {
        let old: Vec<String> = (0..MAX).map(|n| format!("/old/{n}")).collect();
        let now = merged(&old, vec!["/new".into()]);
        assert_eq!(now.len(), MAX);
        assert_eq!(now[0], "/new");
        assert!(!now.contains(&format!("/old/{}", MAX - 1)));
    }
}
