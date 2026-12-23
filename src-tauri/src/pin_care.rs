//! Keeps the pinned apps true to what is installed: their proper names, where
//! an update moved them, and which ones are gone. It only says what it found;
//! the dock changes the pins, and only removes one after looking twice.
use crate::directory::DirItem;
use crate::{app_catalog, util, win};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const APPS_FOLDER: &str = "shell:appsfolder\\";

#[derive(Deserialize)]
pub(crate) struct Pin {
    id: String,
    name: String,
    path: String,
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub(crate) struct Finding {
    id: String,
    /// A better name than the file or package id it was saved with.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Where the app is now.
    #[serde(skip_serializing_if = "Option::is_none")]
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

fn look(pin: &Pin, catalog: &[DirItem]) -> Option<Finding> {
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

/// What should change in these pins. `None` when Windows did not say what is
/// installed: nothing can be concluded from that.
#[tauri::command]
pub(crate) async fn check_pins(pins: Vec<Pin>) -> Option<Vec<Finding>> {
    let groups = app_catalog::list_installed_apps(Some(true)).await;
    if groups.is_empty() {
        return None;
    }
    util::blocking(move || {
        let catalog: Vec<DirItem> = groups.into_iter().flat_map(|group| group.items).collect();
        pins.iter().filter_map(|pin| look(pin, &catalog)).collect()
    })
    .await
    .ok()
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
        let pin = |name: &str, path: &str| Pin {
            id: "p".into(),
            name: name.into(),
            path: path.into(),
        };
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
