//! File and folder commands: listing, opening, moving, thumbnails and the
//! Recycle Bin.

use super::*;

/// Windows "Open with…" dialog for a file.
pub(crate) async fn open_with(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32.exe")
            .arg("shell32.dll,OpenAs_RunDLL")
            .arg(&path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

/// Open the containing folder of a pinned item (selecting it on Windows).
pub(crate) async fn open_location(path: String) -> Result<(), String> {
    util::blocking(move || apps::reveal(&path)).await?
}

/// Move files/folders into a destination folder (drop onto a folder pin).
///
/// Off the UI thread: moving a large folder to another disk takes minutes and
/// used to freeze the dock for all of them. The shell's progress and "same
/// name" dialogs run on the thread that asks for the move.
pub(crate) async fn move_paths(paths: Vec<String>, dest: String) -> Result<(), String> {
    let result = util::blocking(move || win::move_paths(&paths, &dest))
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("move_paths failed: {e}");
    }
    result
}

/// Send files/folders to the Recycle Bin (the dock's own UI confirms first).
/// On the blocking pool so a large delete never blocks the UI thread or an
/// async worker.
pub(crate) async fn trash_paths(paths: Vec<String>) -> Result<(), String> {
    let result = util::blocking(move || win::trash_paths(&paths))
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("trash_paths failed: {e}");
    }
    result
}

/// How many items are in the Recycle Bin (for the trash tile's badge).
pub(crate) async fn trash_count() -> u64 {
    util::blocking(win::trash_count)
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
}

// Emptying the Recycle Bin can take a while (many/large files); on the UI
// thread it would freeze the whole dock until it's done.
pub(crate) async fn empty_trash() -> Result<(), String> {
    let result = util::blocking(win::empty_trash)
        .await
        .and_then(|result| result);
    if let Err(e) = &result {
        log::error!("empty_trash failed: {e}");
    }
    result
}
