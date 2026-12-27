//! How everything was when the bar began: from then on it hears what changes.
use super::hears::News;
use super::{hear, Agent};
use crate::host::block_on;

/// On a thread of its own: some of these take their time.
pub(super) fn readings() {
    // The picture of the desktop may take a while the first time.
    hear(News::World(Box::new(crate::look::plain())));
    hear(News::World(Box::new(crate::look::surroundings())));
    hear(News::Open(block_on(crate::running::open_apps())));
    let attention = crate::win::system_events::attention_windows();
    hear(News::Attention(attention));
    hear(News::Unread(crate::app_notices::app_unread()));
    if let Some(chats) = crate::app_notices::app_chats() {
        hear(News::Chats(chats));
    }
    hear(News::Guess(crate::foresight::suggestion()));
    hear(News::Copied(
        block_on(crate::clipboard::clipboard_summary()),
    ));
    if let Some((level, muted)) = block_on(crate::media::volume_info()) {
        hear(News::Volume(level as f32, muted));
    }
    hear(News::Battery(crate::metrics::battery()));
    let trash = block_on(crate::files::trash_count());
    hear(News::Trash(trash as u32));
    if let Some(on) = block_on(crate::dnd_state()) {
        hear(News::Quiet(on));
    }
    let agent = crate::opencode::current().as_ref().and_then(Agent::of);
    hear(News::Agent(agent));
    hear(News::Lights(crate::plugin_tools::rgb_last()));
    hear(News::Capture(crate::capture_use::capture_use()));
    if let Ok(files) = block_on(crate::file_tray::tray_files()) {
        hear(News::Tray(files));
    }
    if let Some(media) = block_on(crate::media::media_info()) {
        hear(News::Media(Some(media.into())));
    }
    let bluetooth = block_on(crate::connectivity::bluetooth_state());
    hear(News::Bluetooth(bluetooth));
    let wifi = block_on(crate::connectivity::wifi_status());
    hear(News::Wifi(wifi.into()));
    let devices = block_on(crate::device_battery::device_batteries(None));
    hear(News::Devices(devices.into_iter().map(Into::into).collect()));
    hear(News::Coding(block_on(crate::ai_watch::usage(false))));
    #[cfg(debug_assertions)]
    super::gauges::sample();
}
