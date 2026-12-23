//! Global shortcuts: show or hide the dock, the launcher, the first nine items
//! and any group, widget or app the person gave one. Windows hands each
//! combination to one program only, so each registers on its own and a missing
//! one never takes the others with it.
use crate::config::{self, Config, PinnedApp};
use crate::util;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Toggle,
    Launcher,
    /// The nth item on the bar.
    Position(usize),
    /// A pin by id, on the bar or inside a group.
    Pin(String),
}

/// Everything a config asks for.
#[derive(Clone, Debug, PartialEq)]
struct Keys {
    toggle: String,
    launcher: String,
    /// The modifier for 1…9, while those are on.
    positions: Option<String>,
    /// (pin id, combination)
    pins: Vec<(String, String)>,
}

impl From<&Config> for Keys {
    fn from(cfg: &Config) -> Self {
        fn collect(items: &[PinnedApp], out: &mut Vec<(String, String)>) {
            for item in items {
                if let Some(hotkey) = item.hotkey.as_deref().map(str::trim) {
                    if !hotkey.is_empty() {
                        out.push((item.id.clone(), hotkey.to_string()));
                    }
                }
                collect(&item.children, out);
            }
        }
        let mut pins = Vec::new();
        collect(&cfg.pinned, &mut pins);
        Self {
            toggle: cfg.hotkey.trim().into(),
            launcher: cfg.launcher_hotkey.trim().into(),
            positions: cfg.position_hotkeys.then(|| cfg.hotkey_modifier.clone()),
            pins,
        }
    }
}

impl Keys {
    /// What to register, in order of importance: the first to ask for a
    /// combination keeps it. The second list names what cannot be used.
    fn plan(&self) -> (Vec<(Shortcut, String, Action)>, Vec<String>) {
        let mut wanted = vec![
            (self.toggle.clone(), Action::Toggle),
            (self.launcher.clone(), Action::Launcher),
        ];
        wanted.extend(
            self.pins
                .iter()
                .map(|(id, keys)| (keys.clone(), Action::Pin(id.clone()))),
        );
        if let Some(modifier) = &self.positions {
            wanted.extend((1..=9).map(|n| (format!("{modifier}+{n}"), Action::Position(n - 1))));
        }
        let mut taken = std::collections::HashSet::new();
        let (mut plan, mut unusable) = (Vec::new(), Vec::new());
        for (text, action) in wanted.into_iter().filter(|(text, _)| !text.is_empty()) {
            match text.parse::<Shortcut>() {
                Ok(shortcut) if taken.insert(shortcut.id()) => plan.push((shortcut, text, action)),
                // Someone's own choice over one of the nine is not a problem.
                Ok(_) if matches!(action, Action::Position(_)) => {}
                _ => unusable.push(text),
            }
        }
        (plan, unusable)
    }
}

/// What each registered combination does, and the settings that gave it.
#[derive(Default)]
struct Bound {
    keys: Option<Keys>,
    actions: HashMap<u32, Action>,
    /// The ones asked for that do nothing: another program has them.
    refused: Vec<String>,
}

static BOUND: Mutex<Option<Bound>> = Mutex::new(None);
/// One change of all shortcuts at a time. Registering waits for the UI thread,
/// so nothing on that thread may ever wait for this.
static TURN: Mutex<()> = Mutex::new(());

fn bound<T>(with: impl FnOnce(&mut Bound) -> T) -> T {
    let mut slot = BOUND.lock().unwrap_or_else(|e| e.into_inner());
    with(slot.get_or_insert_with(Bound::default))
}

fn apply(app: &AppHandle, keys: Keys) -> Result<(), String> {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let (plan, mut failed) = keys.plan();
    let mut actions = HashMap::new();
    for (shortcut, text, action) in plan {
        match shortcuts.register(shortcut) {
            Ok(()) => {
                actions.insert(shortcut.id(), action);
            }
            Err(error) => {
                log::warn!("Shortcut {text} not registered: {error}");
                // Another program may own one of the nine; the rest still help.
                if !matches!(action, Action::Position(_)) {
                    failed.push(text);
                }
            }
        }
    }
    bound(|b| {
        *b = Bound {
            keys: Some(keys),
            actions,
            refused: failed.clone(),
        }
    });
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("Shortcut not available: {}", failed.join(", ")))
    }
}

/// Register what the settings ask for and follow them from then on: a new
/// profile, a reset, or a pin removed with its shortcut.
pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let changes = config::changes();
    std::thread::spawn(move || loop {
        let keys = Keys::from(&*config::snapshot());
        if bound(|b| b.keys.as_ref() != Some(&keys)) {
            let _ = apply(&app, keys);
        }
        if changes.recv().is_err() {
            return;
        }
        while changes.try_recv().is_ok() {}
    });
}

/// One of the registered combinations was pressed.
pub(crate) fn pressed(app: &AppHandle, shortcut: &Shortcut) {
    match bound(|b| b.actions.get(&shortcut.id()).cloned()) {
        Some(Action::Toggle) => crate::toggle_dock(app),
        Some(Action::Launcher) => crate::show_launcher(app),
        Some(Action::Position(n)) => {
            if !crate::bar::call(crate::bar::Call::Nth(n)) {
                let _ = app.emit("booki://launch-index", n);
            }
        }
        Some(Action::Pin(id)) => crate::activate_pin(app, &id),
        None => {}
    }
}

/// Try the shortcuts being chosen in Settings; the error names those another
/// program already uses.
#[tauri::command]
pub(crate) async fn apply_hotkeys(
    app: AppHandle,
    toggle: String,
    positions: bool,
    modifier: String,
    launcher: Option<String>,
) -> Result<(), String> {
    util::blocking(move || {
        let mut keys = Keys::from(&*config::snapshot());
        keys.toggle = toggle.trim().into();
        keys.positions = positions.then_some(modifier);
        if let Some(launcher) = launcher {
            keys.launcher = launcher.trim().into();
        }
        apply(&app, keys)
    })
    .await?
}

/// The shortcuts that were asked for and do nothing.
#[tauri::command]
pub(crate) fn hotkeys_refused() -> Vec<String> {
    bound(|b| b.refused.clone())
}

/// Whether `accelerator` can be given to `pin`: "ok", "invalid", "booki" (one
/// of Booki's own shortcuts) or "taken" (another program's).
#[tauri::command]
pub(crate) async fn hotkey_check(
    app: AppHandle,
    accelerator: String,
    pin: String,
) -> Result<&'static str, String> {
    util::blocking(move || {
        let Ok(shortcut) = accelerator.parse::<Shortcut>() else {
            return "invalid";
        };
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        match bound(|b| b.actions.get(&shortcut.id()).cloned()) {
            Some(Action::Pin(id)) if id == pin => "ok",
            Some(_) => "booki",
            None => {
                let shortcuts = app.global_shortcut();
                if shortcuts.register(shortcut).is_err() {
                    return "taken";
                }
                let _ = shortcuts.unregister(shortcut);
                "ok"
            }
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Keys {
        Keys {
            toggle: "Alt+Space".into(),
            launcher: "Ctrl+Alt+Space".into(),
            positions: Some("Alt".into()),
            pins: vec![("g".into(), "Ctrl+Shift+G".into())],
        }
    }
    fn action<'a>(plan: &'a [(Shortcut, String, Action)], text: &str) -> Option<&'a Action> {
        let id = text.parse::<Shortcut>().unwrap().id();
        plan.iter()
            .find(|(s, _, _)| s.id() == id)
            .map(|(_, _, a)| a)
    }

    #[test]
    fn every_kind_of_shortcut_has_its_own_action() {
        let (plan, unusable) = keys().plan();
        assert!(unusable.is_empty());
        assert_eq!(plan.len(), 12);
        assert_eq!(action(&plan, "Alt+Space"), Some(&Action::Toggle));
        assert_eq!(action(&plan, "Alt+3"), Some(&Action::Position(2)));
        assert_eq!(
            action(&plan, "Ctrl+Shift+G"),
            Some(&Action::Pin("g".into()))
        );
    }

    #[test]
    fn a_digit_can_belong_to_the_dock_or_a_pin() {
        // Digits used to mean "nth item" whatever they were registered for.
        let (plan, _) = Keys {
            toggle: "Ctrl+Shift+1".into(),
            pins: vec![("g".into(), "Alt+2".into())],
            ..keys()
        }
        .plan();
        assert_eq!(action(&plan, "Ctrl+Shift+1"), Some(&Action::Toggle));
        assert_eq!(action(&plan, "Alt+2"), Some(&Action::Pin("g".into())));
        assert_eq!(action(&plan, "Alt+1"), Some(&Action::Position(0)));
    }

    #[test]
    fn repeated_or_unreadable_combinations_are_named() {
        let (plan, unusable) = Keys {
            pins: vec![
                ("a".into(), "Alt+Space".into()),
                ("b".into(), "Ctrl+Nonsense".into()),
            ],
            ..keys()
        }
        .plan();
        assert_eq!(unusable, ["Alt+Space", "Ctrl+Nonsense"]);
        assert_eq!(action(&plan, "Alt+Space"), Some(&Action::Toggle));
    }

    #[test]
    fn symbols_from_settings_are_understood() {
        for key in [
            "-", "=", "[", "]", "\\", ";", "'", "`", ",", ".", "/", "Space", "PageUp", "F5",
        ] {
            assert!(
                format!("Ctrl+Shift+{key}").parse::<Shortcut>().is_ok(),
                "{key}"
            );
        }
    }
}
