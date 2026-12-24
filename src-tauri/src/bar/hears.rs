//! What the bar hears from the rest of the engine: the same announcements the
//! pages get, and what each reading was when the bar began.
use super::screen::{tell, Tell};
use serde_json::Value;
use tauri::{AppHandle, Listener};

/// One thing that is read, by its name in the event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Topic {
    Media,
    Volume,
    Battery,
    Dnd,
    Trash,
    Stats,
    Devices,
    Plans,
    Agent,
    Updates,
    Copied,
    Wifi,
    Bluetooth,
    Windows,
    Attention,
    Unread,
    Guess,
    Capture,
    World,
    Scene,
    /// A capture of the screen is being made.
    Still,
    /// The notch: what is in front, how much of the screen it takes, the
    /// pointer by it, files left on it and a download.
    Place,
    Screen,
    Near,
    Tray,
    Download,
    /// The profile of the lights that was put on last.
    Lighting,
}

const EVENTS: [(&str, Topic); 27] = [
    ("booki://media-changed", Topic::Media),
    ("booki://volume-changed", Topic::Volume),
    ("booki://battery-changed", Topic::Battery),
    ("booki://dnd-changed", Topic::Dnd),
    ("booki://trash-changed", Topic::Trash),
    ("booki://stats-changed", Topic::Stats),
    ("booki://devices-changed", Topic::Devices),
    ("booki://ai-usage-changed", Topic::Plans),
    (crate::agent_activity::EVENT, Topic::Agent),
    ("booki://app-updates-changed", Topic::Updates),
    ("booki://clip-history-changed", Topic::Copied),
    ("booki://wifi-changed", Topic::Wifi),
    ("booki://bluetooth-changed", Topic::Bluetooth),
    ("booki://windows-changed", Topic::Windows),
    ("booki://attention-changed", Topic::Attention),
    ("booki://unread-changed", Topic::Unread),
    ("booki://suggestion-changed", Topic::Guess),
    ("booki://capture-use-changed", Topic::Capture),
    ("booki://preferences-changed", Topic::World),
    ("booki://scene", Topic::Scene),
    ("booki://place-changed", Topic::Place),
    ("booki://screen", Topic::Screen),
    ("booki://notch-near", Topic::Near),
    ("booki://tray-changed", Topic::Tray),
    ("plugin-download", Topic::Download),
    (crate::plugin_tools::LIGHTING, Topic::Lighting),
    ("booki://capture-session", Topic::Still),
];

/// Once: a bar that is turned off and on again is the same to them.
pub(super) fn listen(app: &AppHandle) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| begin(app));
}

fn begin(app: &AppHandle) {
    for (event, topic) in EVENTS {
        app.listen_any(event, move |event| {
            // Without a value the event only says that it is worth a look.
            match serde_json::from_str(event.payload()) {
                Ok(Value::Null) | Err(_) => {}
                Ok(value) => tell(Tell::Said(topic, value)),
            }
        });
    }
    for event in ["booki://config-changed", "booki://dock-monitor-changed"] {
        app.listen_any(event, |_| tell(Tell::Settings));
    }
    app.listen_any("booki://hot-edge", |_| {
        super::call(super::Call::Beckon { pushed: true });
    });
    for (event, on) in [
        ("booki://display-off", false),
        ("booki://display-on", true),
        ("booki://resume", true),
    ] {
        app.listen_any(event, move |_| tell(Tell::Display(on)));
    }
    for event in ["booki://display-changed", "booki://workarea-changed"] {
        app.listen_any(event, |_| tell(Tell::Settings));
    }
}
