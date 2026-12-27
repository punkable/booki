//! What the Assistant has ready for who wants no AI: a few ways of having the
//! dock, each put on whole with one press and taken back with another.
use serde_json::{json, Map, Value};

/// Its name, the word that tells it and its glyph.
pub(crate) const MOODS: [(&str, &str, &str); 6] = [
    ("work", "moods.work", "keyboard"),
    ("play", "moods.play", "gamepad"),
    ("calm", "moods.calm", "eye-off"),
    ("night", "moods.night", "moon"),
    ("big", "moods.big", "plus"),
    ("small", "moods.small", "minus"),
];

/// The settings each one changes; the others stay as the person has them.
pub(crate) fn mood(name: &str) -> Option<Map<String, Value>> {
    let all = match name {
        "work" => json!({
            "autoHideMode": "smart", "showLabels": true, "showIndicators": true,
            "notchMusic": "brief", "notchLive.predict": true
        }),
        "play" => json!({
            "autoHideMode": "edge", "hideInFullscreen": true, "notchMode": "smart",
            "notchLive.overMaximized": "hide", "notchLive.hideVideo": true
        }),
        "calm" => json!({
            "autoHideMode": "edge", "notchMode": "smart", "notchMusic": "brief",
            "notchLive.volume": false, "notchLive.overMaximized": "dim"
        }),
        "night" => json!({ "theme": "dark", "surfaceStyle": "ink", "surfaceColor": "" }),
        "big" => json!({ "iconSize": 64, "showLabels": true, "compact": false }),
        "small" => json!({ "iconSize": 36, "compact": true }),
        _ => return None,
    };
    all.as_object().cloned()
}

/// What of the settings it would change now: nothing if it is already so.
pub(crate) fn changes(name: &str, now: &Value) -> Map<String, Value> {
    let at = |path: &str| path.split('.').fold(now, |value, key| &value[key]).clone();
    let mut all = mood(name).unwrap_or_default();
    all.retain(|path, value| at(path) != *value);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn each_mood_is_kept_as_it_is_said_and_can_be_taken_back() {
        for (name, ..) in MOODS {
            let mut now = serde_json::to_value(Config::default()).unwrap();
            for (path, value) in mood(name).unwrap() {
                let place = path.split('.').fold(&mut now, |at, key| &mut at[key]);
                *place = value;
            }
            // As it comes from the file: nothing is dropped or put right.
            let read: Config = serde_json::from_value(now).unwrap();
            let read = serde_json::to_value(read).unwrap();
            assert!(
                changes(name, &read).is_empty(),
                "{name}: {:?}",
                changes(name, &read)
            );
        }
        assert!(mood("nothing").is_none());
    }
}
