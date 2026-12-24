//! Unsaved note drafts, for the page that edits them.
use super::*;
pub(crate) async fn read_note_draft(id: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        note_journal::read(
            &config::config_dir(),
            &id,
            win::unprotect_data,
            cfg!(windows),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
pub(crate) async fn clear_note_draft(id: String, expected: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        note_journal::clear(
            &config::config_dir(),
            &id,
            &expected,
            win::unprotect_data,
            cfg!(windows),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
