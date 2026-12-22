//! What owns the screen, as facts the dock and the notch decide with.
use crate::win;
use serde::Serialize;
use std::sync::Mutex;

/// How much of its monitor the foreground app takes. The notch dims over a
/// maximized window and only leaves for a real fullscreen one (#145).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Screen {
    #[default]
    Free,
    Maximized,
    Fullscreen,
}

impl Screen {
    /// The foreground app on the monitor `window` is on (0 = any).
    pub fn on(window: isize) -> Self {
        Self::of(
            win::foreground_maximized_on(window),
            win::is_fullscreen_on(window),
        )
    }

    /// A fullscreen window also covers the work area, so it wins.
    fn of(maximized: bool, fullscreen: bool) -> Self {
        match (fullscreen, maximized) {
            (true, _) => Self::Fullscreen,
            (false, true) => Self::Maximized,
            _ => Self::Free,
        }
    }
}

/// A reading that has to hold for two looks before it counts, so a passing
/// window can't make Booki flap.
#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Settled<T> {
    value: T,
    candidate: T,
    seen: u8,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl<T: Copy + PartialEq> Settled<T> {
    /// The new value, once, when it has settled.
    pub fn update(&mut self, now: T) -> Option<T> {
        if now == self.candidate {
            self.seen = self.seen.saturating_add(1);
        } else {
            self.candidate = now;
            self.seen = 1;
        }
        (self.candidate != self.value && self.seen >= 2).then(|| {
            self.value = self.candidate;
            self.value
        })
    }
}

/// The last settled readings. Events only carry changes; a window that loads
/// (or reloads) after one asks for this instead of guessing.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct Scene {
    pub desktop: bool,
    pub occluded: bool,
    pub fullscreen: bool,
}

pub(crate) static SCENE: Mutex<Scene> = Mutex::new(Scene {
    desktop: false,
    occluded: false,
    fullscreen: false,
});

#[tauri::command]
pub(crate) fn scene_snapshot() -> Scene {
    *SCENE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_wins_over_maximized() {
        assert_eq!(Screen::of(false, false), Screen::Free);
        assert_eq!(Screen::of(true, false), Screen::Maximized);
        assert_eq!(Screen::of(true, true), Screen::Fullscreen);
        assert_eq!(Screen::of(false, true), Screen::Fullscreen);
        assert_eq!(
            serde_json::to_value(Screen::Maximized).unwrap(),
            "maximized"
        );
    }

    #[test]
    fn a_reading_counts_once_after_holding_for_two_looks() {
        let mut screen = Settled::<Screen>::default();
        assert_eq!(screen.update(Screen::Maximized), None);
        assert_eq!(screen.update(Screen::Free), None, "one look is a flicker");
        assert_eq!(screen.update(Screen::Maximized), None);
        assert_eq!(screen.update(Screen::Maximized), Some(Screen::Maximized));
        assert_eq!(screen.update(Screen::Maximized), None, "reported once");
        assert_eq!(screen.update(Screen::Fullscreen), None);
        assert_eq!(screen.update(Screen::Fullscreen), Some(Screen::Fullscreen));
    }
}
