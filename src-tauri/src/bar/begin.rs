//! How everything was when the bar began: from then on it hears what changes.
use super::hears::Topic;
use super::screen::{tell, Tell};
use serde::Serialize;
use tauri::async_runtime::block_on;
use tauri::AppHandle;

fn say(topic: Topic, value: impl Serialize) {
    if let Ok(value) = serde_json::to_value(value) {
        if !value.is_null() {
            tell(Tell::Said(topic, value));
        }
    }
}

/// On a thread of its own: some of these take their time.
pub(super) fn readings(app: &AppHandle) {
    // The picture of the desktop may take a while the first time.
    say(Topic::World, crate::look::plain_surroundings());
    say(
        Topic::World,
        block_on(crate::look::platform_capabilities(app.clone())),
    );
    say(Topic::Windows, block_on(crate::running::open_apps()));
    say(
        Topic::Attention,
        crate::windows_commands::attention_windows(),
    );
    say(Topic::Unread, crate::app_notices::app_unread());
    say(Topic::Guess, crate::foresight::suggestion());
    say(
        Topic::Copied,
        block_on(crate::clipboard::clipboard_summary()),
    );
    say(Topic::Volume, block_on(crate::media::volume_info()));
    say(Topic::Battery, crate::metrics::battery_status());
    say(Topic::Trash, block_on(crate::files::trash_count()));
    say(Topic::Dnd, block_on(crate::dnd_state()));
    say(Topic::Agent, crate::agent_activity());
    say(Topic::Lighting, crate::plugin_tools::rgb_last());
    say(Topic::Capture, crate::capture_use::capture_use());
    if let Ok(files) = block_on(crate::file_tray::tray_files()) {
        say(Topic::Tray, files);
    }
    if let Some(media) = block_on(crate::media::media_info()) {
        say(Topic::Media, serde_json::json!({ "media": media }));
    }
    let bluetooth = block_on(crate::connectivity::bluetooth_state());
    say(Topic::Bluetooth, serde_json::json!({ "on": bluetooth }));
    say(Topic::Wifi, block_on(crate::connectivity::wifi_status()));
    say(
        Topic::Devices,
        block_on(crate::device_battery::device_batteries(app.clone(), None)),
    );
    say(Topic::Plans, block_on(crate::ai_watch::ai_usage(None)));
    #[cfg(debug_assertions)]
    super::gauges::sample();
}
