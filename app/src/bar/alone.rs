//! What Booki does by itself: a first dock that already looks like yours, what
//! an update brought, whether there is a newer Booki or plugin, and the entries
//! of Explorer's menu. All of it waits for a calm moment after it begins.
use super::notes::{Button, Note};
use super::prefs::home;
use super::screen::{here, tell, Tell};
use super::sheet::{Act, Kind};
use super::words::{words, Words};
use super::{pins, Update};
use crate::config::{self, Config, PinnedApp};
use crate::host::block_on;
use crate::native_text;
use std::sync::Mutex;
use std::time::Duration;

/// Looked for again this often, in a session that lasts for days.
const AGAIN: Duration = Duration::from_secs(4 * 3600);
/// The last Booki that was told, and the plugins: once each.
static TOLD: Mutex<String> = Mutex::new(String::new());

pub(super) fn begin() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // The bar may begin again: this does not.
    ONCE.call_once(|| {
        std::thread::spawn(move || {
            // At sign-in Windows begins everything at once: this can wait.
            let login = crate::launched_at_login();
            let wait = |usual: u64, late: u64| {
                std::thread::sleep(Duration::from_secs(if login { late } else { usual }));
            };
            wait(1, 20);
            welcome();
            wait(3, 40);
            explorer_menu();
            wait(4, 30);
            look();
            // All that begins has begun.
            crate::win::platform::give_back(Duration::from_secs(15));
            wait(80, 80);
            plugins();
            loop {
                review();
                std::thread::sleep(AGAIN);
                look();
            }
        });
    });
}

fn text(key: &str) -> &'static str {
    words(native_text::current()).get(key)
}

/// "2.1" of "2.1.3": the others only fix something.
fn part(version: &str) -> String {
    version.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// Installers, updaters and Booki itself are used a lot and belong on no dock.
fn belongs(path: &str) -> bool {
    let file = path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    let not = ["unins", "setup", "install", "update", "booki"];
    // Windows opens it by itself when something fails.
    if path.to_lowercase().contains("feedbackhub") {
        return false;
    }
    let program = file.ends_with(".exe") || file.ends_with(".lnk");
    !path.is_empty() && !(program && not.iter().any(|name| file.contains(name)))
}

/// What is pinned on Windows' taskbar, in the order it was pinned: nobody has
/// said better what they want at hand.
fn on_taskbar() -> Vec<(String, String)> {
    let Some(folder) = dirs::config_dir() else {
        return Vec::new();
    };
    let folder = folder.join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar");
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut links: Vec<_> = files
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "lnk"))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.created().ok()?, path)))
        .collect();
    links.sort();
    links
        .into_iter()
        .filter_map(|(_, path)| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            // The pin of the taskbar goes with it: the dock has the program.
            let target = crate::programs::starts(&path.to_string_lossy())?;
            Some((name, target))
        })
        .collect()
}

/// What is on the taskbar, then the apps that are used the most, a clock and
/// the bin.
fn first_dock(used: Vec<(String, String)>, words: &Words) -> Vec<PinnedApp> {
    let mut seen = std::collections::HashSet::new();
    let mut all = Vec::new();
    for (name, path) in used {
        // A shortcut and its program are one app.
        let same = || crate::programs::of(&path).key;
        if all.len() < 8 && belongs(&path) && seen.insert(same()) {
            pins::add(&mut all, None, &name, &path, "app");
        }
    }
    if all.is_empty() {
        return all;
    }
    pins::add(&mut all, None, "", "", "separator");
    let clock = pins::add(&mut all, None, words.widget("clock"), "", "widget");
    if let Some(clock) = pins::find_mut(&mut all, &clock) {
        clock.widget = Some("clock".into());
    }
    pins::add(&mut all, None, words.get("trash.name"), "", "trash");
    all
}

fn save(edit: impl FnOnce(&mut Config)) {
    let saved = config::update(|cfg| {
        edit(cfg);
        Ok(())
    });
    match saved {
        Ok(_) => {
            crate::bar::look_again();
        }
        Err(error) => log::warn!("The first steps were not kept: {error}"),
    }
}

fn welcome() {
    let cfg = config::snapshot();
    let version = env!("CARGO_PKG_VERSION");
    if !cfg.onboarded {
        let bare = cfg.pinned.iter().all(|pin| pin.kind == "separator");
        let mut first = Vec::new();
        if bare && cfg.usage_recommendations_enabled {
            let used = block_on(crate::launch::frequent_apps(Some(24))).into_iter();
            let used = used.map(|app| (app.name, app.path)).take(8);
            let all = on_taskbar().into_iter().chain(used).collect();
            first = first_dock(all, words(native_text::current()));
        }
        save(|cfg| {
            if !first.is_empty() && cfg.pinned.iter().all(|pin| pin.kind == "separator") {
                cfg.pinned = first;
            }
            cfg.onboarded = true;
            cfg.seen_version = version.into();
        });
        let add = Act::Settings(Some("widgets".into()));
        let add = Button::new("plus", text("overhaul.addWidget"), add).kind(Kind::Primary);
        let note = Note::ask("brand:front", text("guide.first"))
            .says(text("guide.firstHow"))
            .with(add)
            .with(Button::new("", text("cl.ok"), Act::Close));
        tell(Tell::Note(Box::new(note)));
        return;
    }
    if cfg.seen_version == version {
        return;
    }
    let tells = part(&cfg.seen_version) != part(version);
    save(|cfg| cfg.seen_version = version.into());
    if tells {
        // Said beside the dock: a window nobody asked for is in the way.
        let news = Act::Settings(Some(super::NEWS.into()));
        let button = Button::new("sparkles", text("ab.whatsNew"), news);
        let says = format!("Booki {version}");
        tell(Tell::Note(Box::new(Note::news(
            "brand:front",
            says,
            vec![button],
        ))));
    }
}

/// Once a week, what is spare on the dock and what is missing, and why: only
/// when there is something, and not the same twice. It is worked out here, or
/// by the Assistant for who wants her to.
fn review() {
    const WEEK: u64 = 7 * 86_400;
    let cfg = config::snapshot();
    if !cfg.weekly_review || !cfg.usage_recommendations_enabled || !here() {
        return;
    }
    let kept = config::config_dir().join("review.json");
    let read = crate::sealed::read(&kept);
    let (last, before): (u64, String) = read
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let now = (crate::clock::now_ms() / 1000).max(0) as u64;
    let keep = |said: &str| {
        let bytes = serde_json::to_vec(&(now, said)).unwrap_or_default();
        if let Err(error) = crate::sealed::write(&kept, &bytes) {
            log::warn!("the review was not noted: {error}");
        }
    };
    if last == 0 {
        // The first one is told once there is a week to tell of.
        return keep("");
    }
    if now.saturating_sub(last) < WEEK {
        return;
    }
    if cfg.assistant_weekly && crate::assistant::has_key() {
        // Not from a plan that is nearly used up: another day.
        let (does, done) = std::sync::mpsc::channel();
        if !crate::assistant::plan_is_low() {
            tell(Tell::Ponder(does));
            if done.recv_timeout(Duration::from_secs(10)) == Ok(true) {
                keep(&before);
            }
        }
        return;
    }
    let settings = serde_json::to_value(&*cfg).unwrap_or_default();
    let found = block_on(crate::habits::dock_ideas());
    let ideas = home::worth(&settings, found);
    let words = words(native_text::current());
    let all: Vec<String> = ideas.iter().map(|one| home::told(one, words).0).collect();
    let whole = ideas.iter().flat_map(|one| {
        let apps = one.apps.iter().map(|(_, path, _)| path.as_str());
        std::iter::once(one.kind).chain(apps)
    });
    let whole = whole.collect::<Vec<_>>().join("|");
    let Some(first) = all.first().filter(|_| whole != before) else {
        return;
    };
    let says = match all.len() {
        1 => first.clone(),
        many => {
            let more = words.with("review.more", "n", &(many - 1).to_string());
            format!("{first} {more}")
        }
    };
    keep(&whole);
    let sees = Button::new(
        "lightbulb",
        words.get("review.see"),
        Act::Settings(Some("home".into())),
    );
    let note = Note::news("lightbulb", words.get("review.title"), vec![sees]);
    tell(Tell::Note(Box::new(note.says(says))));
}

fn look() {
    if cfg!(booki_dev) || !here() {
        return;
    }
    let Update::There(version, _) = block_on(crate::updates::look()) else {
        return;
    };
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if *told == version {
        return;
    }
    told.clone_from(&version);
    let page = Act::Settings(Some("system".into()));
    let button = Button::new("refresh", text("plugins.review"), page);
    let words = words(native_text::current());
    let says = words.with("toast.updateBody", "version", &version);
    tell(Tell::Note(Box::new(Note::news(
        "refresh",
        says,
        vec![button],
    ))));
}

/// A new Booki may know newer plugins. Nothing is brought by itself.
fn plugins() {
    let old = block_on(crate::plugins::plugins_outdated());
    let kept = config::config_dir().join("plugins-told.txt");
    let now = old.join("|");
    if old.is_empty() || std::fs::read_to_string(&kept).is_ok_and(|told| told == now) {
        return;
    }
    let _ = crate::snapshot::write_bytes(&kept, now.as_bytes());
    let page = Act::Settings(Some("plugins".into()));
    let button = Button::new("plugins", text("plugins.review"), page);
    let words = words(native_text::current());
    let says = words.with("plugins.updatesBody", "list", &old.join(", "));
    let note = Note::news("plugins", words.get("plugins.updatesTitle"), vec![button]);
    tell(Tell::Note(Box::new(note.says(says))));
}

/// "Add to Booki" of Explorer's menu, with the groups there are and in this
/// language. It is written only when something of it is another.
pub(super) fn explorer_menu() {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let cfg = config::snapshot();
    let groups = cfg.pinned.iter().filter(|pin| pin.kind == "group");
    let groups: Vec<String> = groups
        .map(|pin| format!("{}:{}", pin.id, pin.name))
        .collect();
    let now = format!(
        "{}|{}|{}",
        groups.join("|"),
        cfg.context_menu,
        native_text::current()
    );
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last == now {
        return;
    }
    *last = now;
    drop(last);
    let (pin, group) = (text("ctx.addToBooki"), text("ctx.addToGroup"));
    std::thread::spawn(move || {
        let done = crate::launch::sync_context_menu(cfg.context_menu, pin.into(), group.into());
        if let Err(error) = block_on(done) {
            log::warn!("Explorer's menu: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_dock_has_what_is_used_and_nothing_that_installs() {
        let used = [
            ("Edge", "C:/a/msedge.exe"),
            ("Edge", "c:/A/msedge.exe"),
            ("Setup", "C:/b/AppSetup.exe"),
            ("Booki", "C:/b/Booki.exe"),
            ("Bare", ""),
            ("Store", "shell:AppsFolder\\Updates.App"),
        ];
        let used = used.map(|(name, path)| (name.to_string(), path.to_string()));
        let all = first_dock(used.into(), words("en"));
        let kinds: Vec<&str> = all.iter().map(|pin| pin.kind.as_str()).collect();
        assert_eq!(kinds, ["app", "app", "separator", "widget", "trash"]);
        assert_eq!(all[3].widget.as_deref(), Some("clock"));
        assert!(first_dock(Vec::new(), words("en")).is_empty());
        assert_eq!((part("2.1.3"), part("2")), ("2.1".into(), "2".into()));
    }
}
