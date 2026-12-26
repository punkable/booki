//! Every app that can go on the dock, once each: what is installed, what is
//! open and what gets used, told apart by what they really launch. Settings
//! and the dock's add panel draw from this one list.
use crate::{app_catalog, config, programs, usage, util, win};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct ShelfApp {
    pub(crate) name: String,
    pub(crate) path: String,
    /// What it launches: two shortcuts to the same program share it.
    pub(crate) key: String,
    /// One of Windows' own utilities, kept apart from the rest.
    pub(crate) tool: bool,
    pub(crate) open: bool,
    /// Its place among the most used, the first being 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) used: Option<usize>,
    /// On how many of the last days it was used, when that is known.
    pub(crate) days: usize,
}

#[derive(Serialize, Default)]
pub(crate) struct Shelf {
    pub(crate) apps: Vec<ShelfApp>,
    /// The key of each path on the dock, to tell what is there already.
    pub(crate) keys: HashMap<String, String>,
    /// The days Booki has seen; 0 when they are too few to say anything.
    pub(crate) known: usize,
}

/// Reading a shortcut opens its file: once is enough while nothing changes.
static KEYS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub(crate) fn key_of(path: &str) -> String {
    let known = |keys: &Option<HashMap<String, String>>| {
        keys.as_ref().and_then(|keys| keys.get(path).cloned())
    };
    if let Some(key) = known(&KEYS.lock().unwrap_or_else(|e| e.into_inner())) {
        return key;
    }
    let key = find_key(path);
    KEYS.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(path.to_string(), key.clone());
    key
}

/// The same app is the same whatever opens it: a Store app by its id or by the
/// file of its last version, a program by its file or by a shortcut to it.
fn find_key(path: &str) -> String {
    let program = programs::of(path).key;
    if !path.to_lowercase().ends_with(".lnk") || !program.ends_with(".lnk") {
        return program;
    }
    // A shortcut that says something to its program is told by both: a game is
    // not Steam, and two that only start in another folder are the same.
    serde_json::json!(programs::launched(path)[..2]).to_string()
}

/// What was kept under the key of before 2.2.3, under the one of now.
pub(crate) fn key_now(kept: &str) -> String {
    match serde_json::from_str::<Vec<String>>(kept).as_deref() {
        Ok([target, said]) if said.is_empty() && !target.ends_with(".lnk") => {
            programs::of(target).key
        }
        _ => kept.to_string(),
    }
}

/// Booki does not go on its own dock.
fn is_booki(key: &str) -> bool {
    let target = serde_json::from_str::<Vec<String>>(key).ok();
    let target = target.and_then(|parts| parts.into_iter().next());
    let target = target.unwrap_or_else(|| key.to_lowercase());
    matches!(file(&target), "booki" | "booki-dock")
}

fn file(path: &str) -> &str {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let dot = file.rfind('.').filter(|at| *at > 0);
    match dot {
        Some(at) if matches!(&file[at..], ".exe" | ".lnk" | ".url" | ".appref-ms") => &file[..at],
        _ => file,
    }
}

/// Windows' consoles, administration and small utilities, and what development
/// kits leave in the menu. Told by what is launched and where it is kept,
/// since their names are translated.
pub(crate) fn is_tool(key: &str, path: &str) -> bool {
    let target = serde_json::from_str::<Vec<String>>(key)
        .ok()
        .and_then(|parts| parts.into_iter().next())
        .unwrap_or_else(|| key.to_string())
        .replace('\\', "/")
        .to_lowercase();
    const PROGRAMS: [&str; 7] = [
        "powershell",
        "pwsh",
        "cmd",
        "wt",
        "snippingtool",
        "wmplayer",
        "uninstall",
    ];
    const PACKAGES: [&str; 6] = [
        "windowsterminal",
        "powershell",
        "screensketch",
        "zunemusic",
        "zunevideo",
        "windowsmediaplayer",
    ];
    const FOLDERS: [&str; 9] = [
        "/windows powershell/",
        "/windows administrative tools/",
        "/administrative tools/",
        "/windows tools/",
        "/system tools/",
        "/accessibility/",
        "/windows kits/",
        "/windows/system32/",
        "/windows/syswow64/",
    ];
    let kept = path.replace('\\', "/").to_lowercase();
    let program = file(&target);
    PROGRAMS.contains(&program)
        || program
            .strip_prefix("unins")
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
        || target
            .strip_prefix("shell:appsfolder/")
            .unwrap_or(&target)
            .strip_prefix("microsoft.")
            .is_some_and(|app| {
                PACKAGES.iter().any(|name| {
                    app.strip_prefix(name)
                        .is_some_and(|rest| rest.starts_with(['_', '!']))
                })
            })
        || target.ends_with("/windows/regedit.exe")
        || FOLDERS
            .iter()
            .any(|folder| target.contains(folder) || kept.contains(folder))
}

/// Parts of Windows, and Booki, that own windows without being apps.
fn is_furniture(exe: &str) -> bool {
    const FURNITURE: [&str; 7] = [
        "booki",
        "booki-dock",
        "explorer",
        "applicationframehost",
        "searchhost",
        "shellexperiencehost",
        "textinputhost",
    ];
    FURNITURE.contains(&file(&exe.to_lowercase()))
}

struct Used {
    name: String,
    path: String,
    /// Used enough for a utility to be worth offering.
    often: bool,
    days: usize,
}

/// `installed` and `open` are (name, path); the first name for a key stays.
fn arrange(
    installed: Vec<(String, String)>,
    open: Vec<(String, String)>,
    used: Vec<Used>,
    key_of: impl Fn(&str) -> String,
) -> Vec<ShelfApp> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut apps: Vec<ShelfApp> = Vec::new();
    let mut find = |apps: &mut Vec<ShelfApp>, name: String, path: String| {
        let key = key_of(&path);
        *at.entry(key.clone()).or_insert_with(|| {
            let tool = is_tool(&key, &path);
            apps.push(ShelfApp {
                name,
                path,
                key,
                tool,
                open: false,
                used: None,
                days: 0,
            });
            apps.len() - 1
        })
    };
    let listed = !installed.is_empty();
    for (name, path) in installed {
        find(&mut apps, name, path);
    }
    let catalog = apps.len();
    for (name, exe) in open {
        if exe.is_empty() || is_furniture(&exe) {
            continue;
        }
        let name = if name.is_empty() {
            file(&exe).to_string()
        } else {
            name
        };
        let index = find(&mut apps, name, exe);
        apps[index].open = true;
    }
    let mut place = 0;
    for entry in used {
        let packaged = entry
            .path
            .replace('/', "\\")
            .to_lowercase()
            .starts_with("shell:appsfolder\\");
        let index = find(&mut apps, entry.name, entry.path);
        // A Store app that is no longer in the catalog was uninstalled.
        let gone = packaged && listed && index >= catalog && !apps[index].open;
        if apps[index].used.is_none() && !gone && (entry.often || !apps[index].tool) {
            apps[index].used = Some(place);
            apps[index].days = entry.days;
            place += 1;
        }
    }
    apps.retain(|app| !is_booki(&app.key));
    apps.retain(|app| app.used.is_some() || app.open || !listed || at_catalog(app, &at, catalog));
    apps.sort_by_cached_key(|app| crate::util::plain(&app.name));
    apps
}

fn at_catalog(app: &ShelfApp, at: &HashMap<String, usize>, catalog: usize) -> bool {
    at.get(&app.key).is_some_and(|index| *index < catalog)
}

fn paths(pins: &[config::PinnedApp], out: &mut Vec<String>) {
    for pin in pins {
        if !pin.path.is_empty() {
            out.push(pin.path.clone());
        }
        paths(&pin.children, out);
    }
}
pub(crate) async fn app_shelf(refresh: Option<bool>) -> Result<Shelf, String> {
    if refresh.unwrap_or(false) {
        *KEYS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    let installed = app_catalog::list_installed_apps(refresh).await;
    util::blocking(move || {
        let cfg = config::snapshot();
        let installed = installed
            .into_iter()
            .flat_map(|group| group.items)
            .map(|item| (item.name, item.path))
            .collect();
        let open = win::list_windows()
            .into_iter()
            .map(|window| (window.app, window.exe))
            .collect();
        let used = if cfg.usage_recommendations_enabled {
            usage::suggestions(50)
        } else {
            Vec::new()
        };
        // With days enough, only what is used on many of them; before that,
        // what Windows has, without saying how much it is used.
        let days = crate::foresight::days_used();
        let there = programs::There::on(&cfg.pinned);
        let mut used: Vec<Used> = used
            .into_iter()
            .filter(|app| !there.has(&app.path, &app.name))
            .filter_map(|app| {
                let key = programs::of(&app.path).key;
                if days.knows() && !days.often(&key) {
                    return None;
                }
                Some(Used {
                    often: days.knows() || app.runs >= 5 || app.focus_ms >= 600_000,
                    days: if days.knows() { days.of(&key) } else { 0 },
                    name: app.name,
                    path: app.path,
                })
            })
            .collect();
        used.sort_by_key(|app| std::cmp::Reverse(app.days));
        let mut on_dock = Vec::new();
        paths(&cfg.pinned, &mut on_dock);
        Shelf {
            apps: arrange(installed, open, used, key_of),
            keys: on_dock
                .into_iter()
                .map(|path| {
                    let key = key_of(&path);
                    (path, key)
                })
                .collect(),
            known: if days.knows() { days.days } else { 0 },
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(name: &str, path: &str) -> (String, String) {
        (name.into(), path.into())
    }
    fn used(name: &str, path: &str, often: bool) -> Used {
        Used {
            name: name.into(),
            path: path.into(),
            often,
            days: 0,
        }
    }
    /// Shortcuts named after their program, as Windows resolves them.
    fn key(path: &str) -> String {
        path.replace("Start/", "Apps/").replace(".lnk", ".exe")
    }

    #[test]
    fn an_app_is_listed_once_under_its_installed_name() {
        let apps = arrange(
            vec![
                pair("Editor", "C:/Start/editor.lnk"),
                pair("Atom", "C:/Start/atom.lnk"),
            ],
            vec![
                pair("", "C:/Apps/editor.exe"),
                pair("", "C:/Windows/explorer.exe"),
            ],
            vec![used("editor", "C:/Apps/editor.exe", true)],
            key,
        );
        let brief: Vec<_> = apps
            .iter()
            .map(|a| (a.name.as_str(), a.open, a.used))
            .collect();
        assert_eq!(brief, [("Atom", false, None), ("Editor", true, Some(0))]);
    }

    #[test]
    fn an_uninstalled_store_app_is_not_offered_unless_the_catalog_failed() {
        let gone = || vec![used("Removed", "shell:AppsFolder\\Removed!App", true)];
        assert!(!arrange(vec![pair("A", "a.exe")], vec![], gone(), key)
            .iter()
            .any(|app| app.name == "Removed"));
        assert_eq!(arrange(vec![], vec![], gone(), key)[0].used, Some(0));
    }

    #[test]
    fn a_store_app_is_one_by_its_id_and_by_its_file_and_booki_is_none() {
        let id = "shell:AppsFolder\\Maker.Talk_a1b2c3!App";
        let exe = "C:\\Program Files\\WindowsApps\\Maker.Talk_1.4.0.0_x64__a1b2c3\\app\\Talk.exe";
        assert_eq!(find_key(id), find_key(exe));
        let (old, new) = (
            "C:/Apps/Chat/app-1.2.3/chat.exe",
            "C:/Apps/Chat/app-1.3.0/chat.exe",
        );
        assert_eq!(find_key(old), find_key(new), "after it was updated");
        let apps = arrange(
            vec![
                pair("Talk", id),
                pair("Booki", "C:\\Apps\\Booki\\booki-dock.exe"),
            ],
            vec![],
            vec![
                used("Talk", exe, true),
                used("Booki", "C:/Apps/Booki/booki.exe", true),
            ],
            find_key,
        );
        let brief: Vec<_> = apps.iter().map(|app| (&*app.name, app.used)).collect();
        assert_eq!(brief, [("Talk", Some(0))]);
    }

    #[test]
    fn what_was_learned_of_an_app_is_kept_under_its_new_key() {
        let kept = r#"["c:/program files/windowsapps/maker.talk_1.4_x64__a1b2c3/talk.exe",""]"#;
        assert_eq!(key_now(kept), "maker.talk_a1b2c3");
        assert_eq!(
            key_now(r#"["shell:appsfolder/maker.talk_a1b2c3!app",""]"#),
            "maker.talk_a1b2c3"
        );
        let game = r#"["c:/steam/steam.exe","-applaunch 10"]"#;
        assert_eq!(key_now(game), game);
        assert_eq!(key_now("maker.talk_a1b2c3"), "maker.talk_a1b2c3");
    }

    #[test]
    fn utilities_are_told_by_what_they_launch_and_need_real_use() {
        let terminal =
            r#"["c:/windows/system32/windowspowershell/v1.0/powershell.exe","-NoProfile",""]"#;
        assert!(is_tool(terminal, "C:/Menu/Consola.lnk"));
        let same = |path: &str| is_tool(path, path);
        assert!(same(
            "shell:AppsFolder\\Microsoft.ScreenSketch_8wekyb3d8bbwe!App"
        ));
        assert!(same("C:/Apps/unins000.exe"));
        assert!(same("C:\\Windows\\System32\\services.msc"));
        assert!(is_tool(
            "[\"\",\"\"]",
            "C:/Start Menu/Programs/System Tools/Run.lnk"
        ));
        assert!(!same("C:/Apps/editor.exe"));
        assert!(!same("C:/Apps/universe.exe"));
        assert!(!is_tool(
            "[\"\",\"\"]",
            "C:/Start Menu/Programs/File Explorer.lnk"
        ));
        let list = |often| {
            arrange(
                vec![pair("Shell", "cmd.exe")],
                vec![],
                vec![used("Shell", "cmd.exe", often)],
                key,
            )[0]
            .used
        };
        assert_eq!(list(false), None);
        assert_eq!(list(true), Some(0));
    }
}
