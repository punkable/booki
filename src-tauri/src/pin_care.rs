//! Keeps the pinned apps true to what is installed: their proper names, where
//! an update moved them, and which ones are gone. An app leaves the dock only
//! after two looks some minutes apart, because an updater takes its program
//! away for a moment. Nobody is interrupted for it: it is written down in
//! Settings › Notices, with a way back.
use crate::config::{self, PinnedApp};
use crate::directory::DirItem;
use crate::{activity, app_catalog, win};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Installing or removing touches the Start menu many times in a row.
#[cfg_attr(not(windows), allow(dead_code))]
const SETTLE: Duration = Duration::from_secs(8);
const LOOK_AGAIN: Duration = Duration::from_secs(180);
const NEW_PIN: Duration = Duration::from_millis(1_200);

const APPS_FOLDER: &str = "shell:appsfolder\\";

#[derive(Debug, Default, PartialEq)]
struct Finding {
    id: String,
    /// A better name than the file or package id it was saved with.
    name: Option<String>,
    /// Where the app is now.
    path: Option<String>,
    gone: bool,
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn stem(path: &str) -> &str {
    let file = file_name(path);
    match file.rfind('.') {
        Some(dot) if dot > 0 => &file[..dot],
        _ => file,
    }
}

/// "hermes" → "Hermes"; a name with its own capitals stays as it is.
fn titled(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if !name.chars().any(char::is_uppercase) => {
            first.to_uppercase().collect::<String>() + chars.as_str()
        }
        _ => name.to_string(),
    }
}

/// The id of a Store app: "Publisher.App_hash!Entry".
fn package_id(path: &str) -> Option<&str> {
    let path = path.trim();
    path.get(..APPS_FOLDER.len())
        .filter(|start| start.replace('/', "\\").eq_ignore_ascii_case(APPS_FOLDER))
        .map(|_| &path[APPS_FOLDER.len()..])
}

/// "CiderCollective.Cider_a6qxe093bx5xj!App" → "Cider".
fn name_in_package_id(id: &str) -> String {
    let package = id.split(['_', '!']).next().unwrap_or(id);
    titled(package.rsplit('.').next().unwrap_or(package))
}

/// Some programs only say what they were made with.
fn says_something(description: &str) -> bool {
    const EMPTY: &[&str] = &["electron", "application", "app", "launcher", "setup"];
    let lower = description.to_lowercase();
    description.chars().count() <= 40
        && !EMPTY.contains(&lower.as_str())
        && !lower.ends_with(".exe")
        && !lower.starts_with("http")
}

fn find_name(path: &str) -> String {
    if let Some(id) = package_id(path) {
        return win::shell_name(path)
            .filter(|name| !name.contains('!'))
            .unwrap_or_else(|| name_in_package_id(id));
    }
    if path.to_lowercase().ends_with(".exe") {
        if let Some(name) = win::file_description(path).filter(|name| says_something(name)) {
            return name;
        }
    }
    titled(stem(path))
}

/// The name people know an app by. Read once per path.
pub(crate) fn app_name(path: &str) -> String {
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    if path.is_empty() {
        return String::new();
    }
    let names = || NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(name) = names().as_ref().and_then(|names| names.get(path).cloned()) {
        return name;
    }
    let name = find_name(path);
    names()
        .get_or_insert_with(HashMap::new)
        .insert(path.to_string(), name.clone());
    name
}

/// Nobody typed this: it is the file or package id, as it came.
fn is_raw(name: &str, path: &str) -> bool {
    if package_id(path).is_some_and(|id| id == name) {
        return true;
    }
    let lowercase = !name.chars().any(char::is_uppercase);
    lowercase && !name.is_empty() && name == stem(path).to_lowercase()
}

/// `WindowsApps\Name_1.2.3_x64__hash\…` → ("name", "hash"). That folder is
/// another one after each update, and Windows refuses to open from it.
fn package_folder(path: &str) -> Option<(String, String)> {
    let lower = path.replace('/', "\\").to_lowercase();
    let folder = lower.split("\\windowsapps\\").nth(1)?.split('\\').next()?;
    let name = folder.split('_').next()?;
    let hash = folder.rsplit('_').next()?;
    (name != folder && !hash.is_empty()).then(|| (name.to_string(), hash.to_string()))
}

/// The program behind a path, the same for a pin, a shortcut and a window.
pub(crate) fn program(path: &str) -> String {
    if let Some(id) = package_id(path) {
        return id.split('!').next().unwrap_or(id).to_lowercase();
    }
    if let Some((name, hash)) = package_folder(path) {
        return format!("{name}_{hash}");
    }
    let shortcut = path.to_lowercase().ends_with(".lnk");
    let target = shortcut.then(|| win::shortcut_target(path)).flatten();
    target
        .as_deref()
        .unwrap_or(path)
        .replace('/', "\\")
        .to_lowercase()
}

/// The one Store app of that package.
fn store_app(path: &str, catalog: &[DirItem]) -> Option<String> {
    let (name, hash) = package_folder(path)?;
    let family = format!("{name}_{hash}!");
    let mut found = catalog.iter().filter(|item| {
        package_id(&item.path).is_some_and(|id| id.to_lowercase().starts_with(&family))
    });
    let first = found.next()?;
    found.next().is_none().then(|| first.path.clone())
}

/// "app-1.4.2" or "1.4.2" → [1, 4, 2]. Other folders are not versions.
fn version(folder: &str) -> Option<Vec<u64>> {
    let digits = folder.trim_start_matches("app-").trim_start_matches('v');
    let parts = digits
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    (parts.len() > 1).then_some(parts)
}

/// Many programs live in a folder per version and delete the old one: the same
/// file beside it, in the newest version or right above.
fn newer_version(path: &Path) -> Option<PathBuf> {
    let folder = path.ancestors().skip(1).find(|dir| {
        dir.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| version(n).is_some())
    })?;
    let (root, inside) = (folder.parent()?, path.strip_prefix(folder).ok()?);
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let version = version(entry.file_name().to_str()?)?;
            let file = entry.path().join(inside);
            file.is_file().then_some((version, file))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, file)| file)
        .or_else(|| Some(root.join(inside)).filter(|file| file.is_file()))
}

/// The one installed app with that name.
fn by_name(names: &[&str], catalog: &[DirItem]) -> Option<String> {
    let mut found = catalog.iter().filter(|item| {
        names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.name))
    });
    let first = found.next()?;
    // The Start menu can hold the same app for everyone and for this person.
    found
        .all(|item| file_name(&item.path).eq_ignore_ascii_case(file_name(&first.path)))
        .then(|| first.path.clone())
}

/// Only what can be told apart from "not reachable now" counts as gone: a
/// program or shortcut on a disk that is there, or a Store app.
fn is_missing(path: &str) -> bool {
    if package_id(path).is_some() {
        return win::shell_name(path).is_none();
    }
    let lower = path.to_lowercase();
    if ![".exe", ".lnk", ".appref-ms"]
        .iter()
        .any(|end| lower.ends_with(end))
    {
        return false;
    }
    let absent = |path: &str| {
        win::on_fixed_disk(path)
            && std::fs::metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    };
    // An uninstaller can leave its shortcut behind.
    absent(path)
        || lower.ends_with(".lnk")
            && win::shortcut_target(path)
                .is_some_and(|target| target.to_lowercase().ends_with(".exe") && absent(&target))
}

fn look(pin: &PinnedApp, catalog: &[DirItem]) -> Option<Finding> {
    let mut finding = Finding {
        id: pin.id.clone(),
        ..Default::default()
    };
    if let Some(path) = store_app(&pin.path, catalog) {
        finding.path = Some(path);
    } else if is_missing(&pin.path) {
        finding.path = newer_version(Path::new(&pin.path))
            .map(|path| path.to_string_lossy().into_owned())
            .or_else(|| by_name(&[&pin.name, stem(&pin.path)], catalog))
            .filter(|path| !path.eq_ignore_ascii_case(&pin.path) && !is_missing(path));
        finding.gone = finding.path.is_none();
    }
    if !finding.gone && is_raw(&pin.name, &pin.path) {
        finding.name = Some(app_name(finding.path.as_deref().unwrap_or(&pin.path)))
            .filter(|name| !name.is_empty() && *name != pin.name);
    }
    (finding.gone || finding.name.is_some() || finding.path.is_some()).then_some(finding)
}

/// Every app of the bar and its groups, except the ones kept on purpose.
fn app_pins(pins: &[PinnedApp]) -> Vec<PinnedApp> {
    pins.iter()
        .flat_map(|pin| match pin.kind.as_str() {
            "group" => app_pins(&pin.children),
            "app" if !pin.path.is_empty() && !pin.keep => vec![pin.clone()],
            _ => Vec::new(),
        })
        .collect()
}

/// An app that left the dock and where it was, to put it back there.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    pin: PinnedApp,
    group_id: Option<String>,
    index: usize,
}

/// Put `found` into the pins of now. What someone changed since it was looked
/// at (`asked`) is left alone.
fn apply(
    pins: &mut Vec<PinnedApp>,
    asked: &[PinnedApp],
    found: &[Finding],
    leaving: &[String],
) -> Vec<Place> {
    let untouched = |pin: &PinnedApp| {
        !pin.keep
            && asked
                .iter()
                .any(|was| was.id == pin.id && was.path == pin.path && was.name == pin.name)
    };
    let goes = |pin: &PinnedApp| leaving.contains(&pin.id) && untouched(pin);
    let mut places = Vec::new();
    for (index, pin) in pins.iter().enumerate() {
        if goes(pin) {
            places.push(Place {
                pin: pin.clone(),
                group_id: None,
                index,
            });
        }
        for (index, child) in pin.children.iter().enumerate() {
            if goes(child) {
                places.push(Place {
                    pin: child.clone(),
                    group_id: Some(pin.id.clone()),
                    index,
                });
            }
        }
    }
    pins.retain_mut(|pin| {
        let held = !pin.children.is_empty();
        pin.children.retain(|child| !goes(child));
        // A group stays with one app left, not when this took the last one.
        !goes(pin) && !(held && pin.children.is_empty())
    });
    let better = |pin: &mut PinnedApp| {
        let news = found.iter().find(|finding| finding.id == pin.id);
        if let Some(news) = news.filter(|_| untouched(pin)) {
            if let Some(name) = &news.name {
                pin.name.clone_from(name);
            }
            if let Some(path) = &news.path {
                pin.path.clone_from(path);
            }
        }
    };
    for pin in pins.iter_mut() {
        better(pin);
        pin.children.iter_mut().for_each(better);
    }
    places
}

#[derive(Default)]
struct Care {
    /// Pin id → when it was first found missing.
    missing: HashMap<String, Instant>,
}

impl Care {
    /// Which of the missing apps may go now. A whole dock missing at once is
    /// not someone uninstalling: nothing is touched then.
    fn confirmed(&mut self, gone: &[String], now: Instant, total: usize) -> Vec<String> {
        self.missing.retain(|id, _| gone.contains(id));
        for id in gone {
            self.missing.entry(id.clone()).or_insert(now);
        }
        if gone.len() >= 5 && gone.len() * 2 > total {
            return Vec::new();
        }
        gone.iter()
            .filter(|id| now.duration_since(self.missing[*id]) >= LOOK_AGAIN)
            .cloned()
            .collect()
    }

    /// One look at everything. Some(…) when it has to look again.
    fn look(&mut self, app: &AppHandle) -> Option<Duration> {
        let asked = app_pins(&config::snapshot().pinned);
        if asked.is_empty() {
            return None;
        }
        let groups = tauri::async_runtime::block_on(app_catalog::list_installed_apps(Some(true)));
        // Windows did not say what is installed: nothing follows from that.
        if groups.is_empty() {
            return Some(LOOK_AGAIN);
        }
        let catalog: Vec<DirItem> = groups.into_iter().flat_map(|group| group.items).collect();
        let found: Vec<Finding> = asked.iter().filter_map(|pin| look(pin, &catalog)).collect();
        let gone: Vec<String> = found
            .iter()
            .filter(|finding| finding.gone)
            .map(|finding| finding.id.clone())
            .collect();
        let leaving = self.confirmed(&gone, Instant::now(), asked.len());
        if found.iter().any(|finding| !finding.gone) || !leaving.is_empty() {
            let mut places = Vec::new();
            let saved = config::update(|cfg| {
                places = apply(&mut cfg.pinned, &asked, &found, &leaving);
                Ok(())
            });
            if let Err(error) = saved {
                log::warn!("pins could not be put right: {error}");
                return Some(LOOK_AGAIN);
            }
            // Nobody asked for it: a dock in use may take it in later.
            let _ = app.emit(
                "booki://config-changed",
                serde_json::json!({ "quiet": true }),
            );
            if !places.is_empty() {
                let names = places.iter().map(|place| place.pin.name.clone()).collect();
                let pins = places
                    .iter()
                    .filter_map(|place| serde_json::to_value(place).ok())
                    .collect();
                activity::note(app, "gone", names, String::new(), pins);
            }
        }
        (gone.len() > leaving.len()).then_some(LOOK_AGAIN + Duration::from_secs(1))
    }
}

static CATALOG_MOVED: AtomicBool = AtomicBool::new(false);

/// Something was installed or removed.
#[cfg(windows)]
pub(crate) fn catalog_moved() {
    CATALOG_MOVED.store(true, Ordering::Relaxed);
    config::announce_change();
}

pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let changes = config::changes();
    std::thread::spawn(move || {
        let pins = || -> Vec<(String, String)> {
            app_pins(&config::snapshot().pinned)
                .into_iter()
                .map(|pin| (pin.id, pin.path))
                .collect()
        };
        let mut care = Care::default();
        let mut known = pins();
        // At sign-in Windows is starting everything at once.
        let rush = crate::LAUNCHED_AT_LOGIN.load(Ordering::Relaxed);
        let mut due = Some(Instant::now() + Duration::from_secs(if rush { 60 } else { 5 }));
        loop {
            let woken = match due {
                Some(due) => changes.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => changes.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match woken {
                Ok(()) => {
                    while changes.try_recv().is_ok() {}
                    let now = pins();
                    if CATALOG_MOVED.swap(false, Ordering::Relaxed) {
                        due = Some(Instant::now() + SETTLE);
                    } else if now != known {
                        let soon = Instant::now() + NEW_PIN;
                        due = Some(due.map_or(soon, |due| due.min(soon)));
                    }
                    known = now;
                }
                Err(RecvTimeoutError::Timeout) => {
                    due = care.look(&app).map(|wait| Instant::now() + wait);
                    known = pins();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, path: &str) -> DirItem {
        DirItem {
            name: name.into(),
            path: path.into(),
            is_dir: false,
            ..Default::default()
        }
    }

    fn pinned(id: &str, name: &str, path: &str) -> PinnedApp {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name, "path": path })).unwrap()
    }
    fn group(id: &str, children: Vec<PinnedApp>) -> PinnedApp {
        PinnedApp {
            kind: "group".into(),
            children,
            ..pinned(id, id, "")
        }
    }
    fn gone(id: &str) -> Finding {
        Finding {
            id: id.into(),
            gone: true,
            ..Default::default()
        }
    }

    #[test]
    fn an_app_leaves_after_a_second_look_and_a_whole_dock_never_does() {
        let mut care = Care::default();
        let start = Instant::now();
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        assert!(care.confirmed(&ids(&["a"]), start, 8).is_empty());
        assert!(care
            .confirmed(&ids(&["a", "b"]), start + LOOK_AGAIN / 2, 8)
            .is_empty());
        assert_eq!(
            care.confirmed(&ids(&["a", "b"]), start + LOOK_AGAIN, 8),
            ["a"]
        );
        // It came back meanwhile: its time starts over.
        assert!(care.confirmed(&[], start + LOOK_AGAIN, 8).is_empty());
        assert!(care
            .confirmed(&ids(&["a"]), start + LOOK_AGAIN * 2, 8)
            .is_empty());
        let all = ids(&["a", "b", "c", "d", "e"]);
        care.confirmed(&all, start, 6);
        assert!(care.confirmed(&all, start + LOOK_AGAIN * 9, 6).is_empty());
    }

    #[test]
    fn what_is_found_is_put_into_the_pins_of_now() {
        let asked = vec![
            pinned("1", "Atom", "C:/atom.exe"),
            group(
                "g",
                vec![
                    pinned("2", "Orca", "C:/orca.exe"),
                    pinned("3", "cider", "C:/old/cider.exe"),
                ],
            ),
            group("h", vec![pinned("4", "Solo", "C:/solo.exe")]),
            pinned("5", "Mail", "C:/mail.exe"),
        ];
        let better = Finding {
            id: "3".into(),
            name: Some("Cider".into()),
            path: Some("C:/new/cider.exe".into()),
            gone: false,
        };
        let found = [gone("2"), better, gone("4"), gone("5")];
        let leaving = ["2", "4", "5"].map(String::from);
        let mut pins = asked.clone();
        // Renamed by hand since: it is not the one that was looked at.
        pins[3].name = "My mail".into();
        let places = apply(&mut pins, &app_pins(&asked), &found, &leaving);
        let shape: Vec<_> = pins
            .iter()
            .map(|pin| (pin.id.as_str(), pin.children.len()))
            .collect();
        assert_eq!(
            shape,
            [("1", 0), ("g", 1), ("5", 0)],
            "an emptied group goes with its app"
        );
        assert_eq!(pins[1].children[0].name, "Cider");
        assert_eq!(pins[1].children[0].path, "C:/new/cider.exe");
        let places: Vec<_> = places
            .iter()
            .map(|place| {
                (
                    place.pin.id.as_str(),
                    place.group_id.as_deref(),
                    place.index,
                )
            })
            .collect();
        assert_eq!(places, [("2", Some("g"), 0), ("4", Some("h"), 0)]);
        // Kept on purpose, nobody judges it.
        let kept = PinnedApp {
            keep: true,
            ..pinned("6", "Old", "C:/old.exe")
        };
        assert!(app_pins(&[kept]).is_empty());
    }

    #[test]
    fn ids_and_file_names_become_names() {
        let cider = "shell:AppsFolder\\CiderCollective.Cider_a6qxe093bx5xj!App";
        assert!(is_raw("CiderCollective.Cider_a6qxe093bx5xj!App", cider));
        assert_eq!(
            name_in_package_id("CiderCollective.Cider_a6qxe093bx5xj!App"),
            "Cider"
        );
        assert!(is_raw("hermes", "C:\\Apps\\Hermes.exe"));
        assert_eq!(titled("hermes"), "Hermes");
        assert_eq!(titled("iTunes"), "iTunes");
        // Names people wrote, or that are fine, stay.
        assert!(!is_raw("Mi música", cider));
        assert!(!is_raw("Hermes", "C:\\Apps\\Hermes.exe"));
        assert!(!is_raw("correo", "C:\\Apps\\hermes.exe"));
    }

    #[test]
    fn a_store_app_is_found_by_its_package_after_an_update() {
        let catalog = [app(
            "Cider",
            "shell:AppsFolder\\CiderCollective.Cider_a6qxe093bx5xj!App",
        )];
        let old = "C:\\Program Files\\WindowsApps\\CiderCollective.Cider_2.0.1_x64__a6qxe093bx5xj\\Cider.exe";
        assert_eq!(store_app(old, &catalog).as_deref(), Some(&*catalog[0].path));
        assert_eq!(store_app("C:\\Apps\\Cider.exe", &catalog), None);
        assert_eq!(program(old), program(&catalog[0].path));
        assert_eq!(program("C:/Apps/Cider.exe"), "c:\\apps\\cider.exe");
    }

    #[test]
    fn an_app_that_changed_folder_with_its_version_is_followed() {
        let root = std::env::temp_dir().join(format!("booki-care-{}", std::process::id()));
        for folder in ["app-1.9.0", "app-1.10.0", "packages"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for folder in ["app-1.9.0", "app-1.10.0"] {
            std::fs::write(root.join(folder).join("Godwit.exe"), b"x").unwrap();
        }
        let gone = root.join("app-1.2.0").join("Godwit.exe");
        assert_eq!(
            newer_version(&gone),
            Some(root.join("app-1.10.0").join("Godwit.exe"))
        );
        assert_eq!(
            newer_version(&root.join("app-1.2.0").join("Other.exe")),
            None
        );
        assert_eq!(newer_version(&root.join("bin").join("Godwit.exe")), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_app_is_replaced_by_the_installed_one_with_its_name_or_is_gone() {
        let pin = |name: &str, path: &str| pinned("p", name, path);
        let catalog = [
            app("Claude", "shell:AppsFolder\\Claude_pzs8sxrjxfjjc!Claude"),
            app("Notes", "C:\\a\\Notes.lnk"),
            app("Notes", "C:\\b\\Other notes.lnk"),
        ];
        assert_eq!(
            by_name(&["claude"], &catalog).as_deref(),
            Some(&*catalog[0].path)
        );
        assert_eq!(
            by_name(&["Notes"], &catalog),
            None,
            "two different apps share that name"
        );
        // On a disk that is there; a path without one is never judged.
        let nowhere = std::env::temp_dir().join("booki-nowhere").join("orca.exe");
        let gone = look(&pin("Orca", &nowhere.to_string_lossy()), &catalog).unwrap();
        assert!(gone.gone && gone.path.is_none() && gone.name.is_none());
        // Folders and documents are never judged.
        assert_eq!(look(&pin("Trabajo", "/nowhere/trabajo"), &catalog), None);
    }
}
