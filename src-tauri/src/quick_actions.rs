//! What the launcher can do to the PC itself.
use crate::readings::{refresh, Reading};
use crate::{dnd, util, win};

#[tauri::command]
pub(crate) async fn quick_action(action: String) -> Result<(), String> {
    util::blocking(move || match action.as_str() {
        "lock" => win::lock_screen(),
        // Returns once the PC is awake again.
        "sleep" => win::sleep(),
        "dnd-on" | "dnd-off" => {
            let result = dnd::choose(action == "dnd-on");
            refresh(Reading::Dnd);
            result
        }
        _ => Err("unknown action".into()),
    })
    .await?
}
