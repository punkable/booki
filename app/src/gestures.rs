//! What the mouse does on the dock besides pressing, each with its switch.
use crate::config::Config;

/// The gestures there are, and whether each is there without asking for it.
/// Ctrl and the wheel changed the look of a widget for who only wanted to zoom.
pub(crate) const GESTURES: [(&str, bool); 6] = [
    ("wheelVolume", true),
    ("wheelLook", false),
    ("middle", true),
    ("doubleEmpty", true),
    ("dragOut", true),
    ("dragBar", true),
];

impl Config {
    pub(crate) fn takes(&self, gesture: &str) -> bool {
        let usual = GESTURES.iter().find(|(name, _)| *name == gesture);
        let own = self.gestures.get(gesture).and_then(|own| own.as_bool());
        own.unwrap_or_else(|| usual.is_none_or(|(_, on)| *on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_is_as_somebody_left_it_and_as_it_was_for_the_rest() {
        let own = serde_json::json!({ "gestures": { "wheelLook": true, "middle": false, "dragOut": "x" } });
        let cfg: Config = serde_json::from_value(own).unwrap();
        assert!(cfg.takes("wheelLook") && !cfg.takes("middle") && cfg.takes("dragOut"));
        let usual = Config::default();
        for (gesture, on) in GESTURES {
            assert_eq!(usual.takes(gesture), on, "{gesture}");
        }
    }
}
