//! What owns the screen, as facts the dock and the notch decide with.
use crate::win;
use serde::Serialize;
use std::sync::Mutex;

/// How much of its monitor the foreground app takes. The notch dims over a
/// maximized window and only leaves for a real fullscreen one (#145).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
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

/// All that decides, outside of Booki, whether the dock should be there. It
/// goes out whole (`booki://scene`) whenever something in it settles: told in
/// pieces, the dock acted on the first one and took it back with the second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct Scene {
    /// The desktop itself is in front, on the dock's monitor.
    pub desktop: bool,
    /// A window is over the dock's place.
    pub occluded: bool,
    pub fullscreen: bool,
    /// An app the person wants the dock away from is in front.
    pub away: bool,
}

/// Whether one of `apps` is in front. While Windows changes windows there is
/// none for an instant: that is not leaving the app.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn away_from(apps: &[String], front: impl FnOnce() -> String, was: bool) -> bool {
    if apps.is_empty() {
        return false;
    }
    match front() {
        front if front.is_empty() => was,
        front => apps.contains(&front),
    }
}

pub(crate) static SCENE: Mutex<Scene> = Mutex::new(Scene {
    desktop: false,
    occluded: false,
    fullscreen: false,
    away: false,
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
    fn the_dock_stays_away_from_the_apps_of_the_list() {
        let apps = ["game.exe".to_string()];
        assert!(away_from(&apps, || "game.exe".into(), false));
        assert!(!away_from(&apps, || "mail.exe".into(), true));
        assert!(away_from(&apps, String::new, true), "between two windows");
        assert!(!away_from(&[], || unreachable!(), true), "nobody is asked");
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
