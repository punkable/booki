//! The dock window: monitor choice, placement on an edge, hiding and revealing.

use super::*;
use crate::bar::{self, Call};

/// `monitor: -2` means "follow the pointer": the dock lives on the display
/// the pointer settled on last, chosen by `start_monitor_follow`.
pub(crate) const FOLLOW_POINTER: i32 = -2;
static FOLLOWED: Mutex<String> = Mutex::new(String::new());

#[cfg(windows)]
fn monitor_name_at_cursor(_: &AppHandle) -> Option<String> {
    win::monitor_at_cursor()
}

#[cfg(not(windows))]
fn monitor_name_at_cursor(app: &AppHandle) -> Option<String> {
    let point = app.cursor_position().ok()?;
    app.available_monitors().ok()?.into_iter().find_map(|m| {
        let (p, z) = (m.position(), m.size());
        let inside = point.x >= p.x as f64
            && point.y >= p.y as f64
            && point.x < p.x as f64 + z.width as f64
            && point.y < p.y as f64 + z.height as f64;
        inside.then(|| m.name().cloned().unwrap_or_default())
    })
}

/// With "follow the pointer", move the dock once the pointer has rested on
/// another display for a moment, so crossing a screen on the way somewhere
/// does not drag the dock along.
pub(crate) fn start_monitor_follow(app: AppHandle) {
    std::thread::spawn(move || {
        let mut candidate = String::new();
        let mut since = std::time::Instant::now();
        loop {
            // Most people never turn this on: look for the setting, not the pointer.
            let following = config::selected_monitor() == FOLLOW_POINTER;
            std::thread::sleep(std::time::Duration::from_millis(if following {
                350
            } else {
                3000
            }));
            if !following {
                candidate.clear();
                continue;
            }
            let Some(name) = monitor_name_at_cursor(&app) else {
                continue;
            };
            if *FOLLOWED.lock().unwrap() == name {
                candidate.clear();
                continue;
            }
            if candidate != name {
                candidate = name;
                since = std::time::Instant::now();
                continue;
            }
            if since.elapsed() < std::time::Duration::from_millis(900) {
                continue;
            }
            let cfg = config::load();
            if cfg.monitor != FOLLOW_POINTER {
                candidate.clear();
                continue;
            }
            *FOLLOWED.lock().unwrap() = candidate.clone();
            crate::DISPLAYS.fetch_add(1, Ordering::Relaxed);
            bar::place_again();
            let _ = app.emit("booki://dock-monitor-changed", candidate.clone());
            #[cfg(windows)]
            crate::look::settings_moved(&app); // that screen has its own picture
        }
    });
}

/// A screen, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Display {
    pub name: String,
    pub at: [i32; 2],
    pub size: [u32; 2],
    pub scale: f64,
    pub primary: bool,
}
impl Display {
    pub(crate) fn position(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.at[0], self.at[1])
    }
    pub(crate) fn size(&self) -> PhysicalSize<u32> {
        PhysicalSize::new(self.size[0], self.size[1])
    }
    pub(crate) fn scale_factor(&self) -> f64 {
        self.scale
    }
}

/// All of them. On Windows it waits for no other thread.
pub(crate) fn displays(app: &AppHandle) -> Vec<Display> {
    #[cfg(windows)]
    {
        let _ = app;
        win::displays::displays()
    }
    #[cfg(not(windows))]
    {
        let name = |one: &tauri::Monitor| one.name().cloned().unwrap_or_default();
        let first = app.primary_monitor().ok().flatten();
        let first = first.map(|one| name(&one));
        let all = app.available_monitors().unwrap_or_default().into_iter();
        all.map(|one| Display {
            at: [one.position().x, one.position().y],
            size: [one.size().width, one.size().height],
            scale: one.scale_factor(),
            primary: first.as_ref() == Some(&name(&one)),
            name: name(&one),
        })
        .collect()
    }
}

/// Prefer the stable display name. Keep the preference while disconnected.
pub(crate) fn pick_monitor(app: &AppHandle) -> Option<Display> {
    let cfg = config::load();
    let followed = FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    choose(displays(app), &cfg, &followed)
}
fn choose(all: Vec<Display>, cfg: &config::Config, followed: &str) -> Option<Display> {
    let named = |name: &str| all.iter().find(|one| one.name == name).cloned();
    let primary = || {
        let primary = all.iter().find(|one| one.primary);
        primary.or(all.first()).cloned()
    };
    if cfg.monitor == FOLLOW_POINTER {
        if let Some(display) = named(followed) {
            return Some(display);
        }
    }
    if !cfg.monitor_name.is_empty() {
        return named(&cfg.monitor_name).or_else(primary);
    }
    let numbered = usize::try_from(cfg.monitor).ok();
    let numbered = numbered.and_then(|at| all.get(at).cloned());
    numbered.or_else(primary)
}

/// The dock's window, to ask Windows about its screen.
#[cfg(windows)]
pub(crate) fn anchor() -> isize {
    bar::window()
}

/// Whether the dock is on the screen.
pub(crate) fn is_out() -> bool {
    bar::out()
}

/// Another Booki was opened: this one shows itself.
pub(crate) fn reveal_running_dock() {
    bar::call(Call::Summon { keyboard: true });
}

/// Open the quick launcher.
pub(crate) fn show_launcher() {
    if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        bar::call(Call::Launcher);
    }
}

/// The shortcut of one pin was pressed.
pub(crate) fn activate_pin(id: &str) {
    if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        bar::call(Call::Pin(id.into()));
    }
}

pub(crate) fn toggle_dock() {
    if !FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        bar::call(Call::Toggle);
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn the_screen_that_was_chosen_or_the_first_one() {
        let one = |name: &str, primary| Display {
            name: name.into(),
            at: [0, 0],
            size: [100, 100],
            scale: 1.0,
            primary,
        };
        let all = || vec![one("a", false), one("b", true), one("c", false)];
        let pick = |monitor: i32, name: &str, followed: &str| {
            let cfg = config::Config {
                monitor,
                monitor_name: name.into(),
                ..Default::default()
            };
            choose(all(), &cfg, followed).unwrap().name
        };
        assert_eq!(pick(-1, "", ""), "b");
        assert_eq!(pick(2, "", ""), "c");
        assert_eq!(pick(9, "", ""), "b", "it was unplugged");
        assert_eq!(pick(0, "c", ""), "c");
        assert_eq!(pick(0, "gone", ""), "b");
        assert_eq!(pick(FOLLOW_POINTER, "", "a"), "a");
        assert_eq!(pick(FOLLOW_POINTER, "", "gone"), "b");
        assert!(choose(Vec::new(), &config::Config::default(), "").is_none());
    }
}
