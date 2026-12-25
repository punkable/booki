//! What program is behind a path, said the same way for a pin, a shortcut and
//! an open window. The dots under the icons, what Booki learns and what it
//! suggests all compare this.
use crate::win::{self, Shortcut, WindowInfo};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const APPS_FOLDER: &str = "shell:appsfolder\\";

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Program {
    /// "name_hash" for a Store app; else its file, without the folder of its
    /// version. A shortcut that gives its program something to do is only
    /// itself: a game is not Steam.
    pub(crate) key: String,
    /// The AppUserModelID it declares, in lower case.
    pub(crate) id: String,
    /// Where the program of a shortcut is.
    pub(crate) folder: String,
}

fn tidy(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

pub(crate) fn folder(path: &str) -> &str {
    path.rfind(['\\', '/']).map_or("", |at| &path[..at])
}

/// The id of a Store app: "Publisher.App_hash!Entry".
pub(crate) fn package_id(path: &str) -> Option<&str> {
    let path = path.trim();
    path.get(..APPS_FOLDER.len())
        .filter(|start| start.replace('/', "\\").eq_ignore_ascii_case(APPS_FOLDER))
        .map(|_| &path[APPS_FOLDER.len()..])
}

/// What Windows calls a thing of its own, as a path that opens it: an app of
/// its list of apps, the Recycle Bin or a file.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pinnable(name: &str) -> Option<String> {
    const APPS: [&str; 2] = [
        "::{4234d49b-0245-4df3-b780-3893943456e1}\\",
        "shell:appsfolder\\",
    ];
    const BIN: &str = "::{645ff040-5081-101b-9f08-00aa002f954e}";
    let lower = name.to_ascii_lowercase();
    if let Some(start) = APPS.iter().find(|start| lower.starts_with(*start)) {
        let app = &name[start.len()..];
        return (!app.is_empty()).then(|| format!("shell:AppsFolder\\{app}"));
    }
    let file = lower.as_bytes().get(1..3) == Some(b":\\") || lower.starts_with("\\\\");
    (file || lower == BIN).then(|| name.to_string())
}

/// `WindowsApps\Name_1.2.3_x64__hash\…` → ("name", "hash"). That folder is
/// another one after each update, and Windows refuses to open from it.
pub(crate) fn package_folder(path: &str) -> Option<(String, String)> {
    let lower = tidy(path);
    let folder = lower.split("\\windowsapps\\").nth(1)?.split('\\').next()?;
    let name = folder.split('_').next()?;
    let hash = folder.rsplit('_').next()?;
    (name != folder && !hash.is_empty()).then(|| (name.to_string(), hash.to_string()))
}

/// "app-1.4.2" or "1.4.2" → [1, 4, 2]. Other folders are not versions.
pub(crate) fn version(folder: &str) -> Option<Vec<u64>> {
    let digits = folder.trim_start_matches("app-").trim_start_matches('v');
    let parts = digits
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    (parts.len() > 1).then_some(parts)
}

/// Many programs live in a folder per version, another one after each update.
fn unversioned(path: &str) -> String {
    let kept: Vec<&str> = path
        .split('\\')
        .filter(|part| version(part).is_none())
        .collect();
    kept.join("\\")
}

/// The program a shortcut starts, when it only starts it. What is installed
/// with Squirrel (Discord, Slack) goes through an updater told which one.
fn started(target: &str, args: &str) -> Option<String> {
    if args.trim().is_empty() {
        return Some(target.to_string());
    }
    const TOLD: &str = "--processstart";
    let args = args.to_lowercase();
    let told = args[args.find(TOLD)? + TOLD.len()..].trim_start_matches([' ', '=']);
    let name = match told.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => told.split_whitespace().next(),
    }?;
    (file_name(target) == "update.exe" && !name.is_empty())
        .then(|| format!("{}\\{name}", folder(target)))
}

fn of_shortcut(path: &str, link: &Shortcut) -> Program {
    let target = tidy(&link.target);
    let key = match package_folder(&target) {
        Some((name, hash)) => format!("{name}_{hash}"),
        None => started(&target, &link.args)
            .filter(|program| !program.is_empty())
            .map_or_else(|| tidy(path), |program| unversioned(&program)),
    };
    Program {
        key,
        id: tidy(&link.app_id),
        folder: folder(&target).to_string(),
    }
}

/// Reading a shortcut opens its file: once is enough until the Start menu
/// changes. One that could not be read is tried again now and then.
type Known = HashMap<String, (Option<Shortcut>, Instant)>;
static SHORTCUTS: Mutex<Option<Known>> = Mutex::new(None);

pub(crate) fn shortcut(path: &str) -> Option<Shortcut> {
    let known = || SHORTCUTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((link, at)) = known().as_ref().and_then(|known| known.get(path)) {
        if link.is_some() || at.elapsed() < Duration::from_secs(300) {
            return link.clone();
        }
    }
    let link = win::shortcut(path);
    let entry = (link.clone(), Instant::now());
    known()
        .get_or_insert_with(HashMap::new)
        .insert(path.to_string(), entry);
    link
}

/// Shortcuts may point somewhere else now.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn forget() {
    *SHORTCUTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) fn of(path: &str) -> Program {
    if let Some(id) = package_id(path) {
        let id = tidy(id);
        return Program {
            key: id.split('!').next().unwrap_or(&id).to_string(),
            id,
            ..Program::default()
        };
    }
    if path.to_lowercase().ends_with(".lnk") {
        return shortcut(path).map_or_else(
            || Program {
                key: tidy(path),
                ..Program::default()
            },
            |link| of_shortcut(path, &link),
        );
    }
    Program {
        key: match package_folder(path) {
            Some((name, hash)) => format!("{name}_{hash}"),
            None => unversioned(&tidy(path)),
        },
        ..Program::default()
    }
}

/// The program of an open window. The frame around a Store app belongs to
/// Windows; the id it declares says which app it is.
pub(crate) fn of_window(window: &WindowInfo) -> Program {
    let id = tidy(&window.id);
    let key = match id.split_once('!') {
        Some((package, _)) => package.to_string(),
        None => of(&window.exe).key,
    };
    Program {
        key,
        id,
        folder: folder(&tidy(&window.exe)).to_string(),
    }
}

/// What is launched by a path, with its arguments and folder: two shortcuts
/// to the same thing say the same.
pub(crate) fn launched(path: &str) -> [String; 3] {
    let plain = |path: &str| path.replace('\\', "/").to_lowercase();
    let link = path
        .to_ascii_lowercase()
        .ends_with(".lnk")
        .then(|| shortcut(path))
        .flatten()
        .filter(|link| !link.target.is_empty());
    match link {
        Some(link) => [plain(&link.target), link.args, plain(&link.folder)],
        None => [plain(path), String::new(), String::new()],
    }
}

/// The program a shortcut opens, as it is written, when the shortcut says no
/// more than whose it is.
pub(crate) fn starts(link: &str) -> Option<String> {
    let link = shortcut(link)?;
    let plain = link.args.trim().is_empty() || is_profile(&link.args);
    let program = link.target.to_lowercase().ends_with(".exe");
    (plain && program && std::path::Path::new(&link.target).is_file()).then_some(link.target)
}

/// What there is on the dock already, in a group or out of it. The same app may
/// be there by a shortcut that says something to it (a profile of a browser),
/// or by another file: then its program, or its name, tells.
pub(crate) struct There {
    keys: std::collections::HashSet<String>,
    names: std::collections::HashSet<String>,
}
fn plain_name(name: &str) -> String {
    let letters = name.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}
impl There {
    pub(crate) fn on(pins: &[crate::config::PinnedApp]) -> Self {
        let all = pins
            .iter()
            .flat_map(|pin| std::iter::once(pin).chain(&pin.children))
            .filter(|pin| pin.kind == "app" && !pin.path.is_empty());
        let mut there = Self {
            keys: Default::default(),
            names: Default::default(),
        };
        for pin in all {
            there.keys.insert(of(&pin.path).key);
            let [target, args, _] = launched(&pin.path);
            if is_profile(&args) {
                there.keys.insert(of(&target).key);
            }
            there.names.insert(plain_name(&pin.name));
        }
        there.names.remove("");
        there
    }
    pub(crate) fn has(&self, path: &str, name: &str) -> bool {
        self.keys.contains(&of(path).key) || self.names.contains(&plain_name(name))
    }
}
/// It only says whose the browser is: it is the browser all the same.
fn is_profile(args: &str) -> bool {
    let args = args.to_lowercase();
    args.contains("--profile-directory") && !args.contains("--app")
        || args.trim_start().starts_with("-p ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_is_in_a_group_is_on_the_dock() {
        let app = |name: &str, path: &str| crate::config::PinnedApp {
            kind: "app".into(),
            name: name.into(),
            path: path.into(),
            ..Default::default()
        };
        let group = crate::config::PinnedApp {
            kind: "group".into(),
            name: "Private".into(),
            children: vec![app("Helium", "C:/Links/Helium.lnk")],
            ..Default::default()
        };
        let there = There::on(&[group, app("Mail", "C:/mail/mail.exe")]);
        assert!(there.has("C:/Users/a/Helium/chrome.exe", "helium"));
        assert!(there.has("c:\\mail\\MAIL.exe", "Another name"));
        assert!(!there.has("C:/chrome/chrome.exe", "Chrome") && !there.has("C:/x.exe", ""));
        assert!(is_profile("--profile-directory=\"Default\"") && !is_profile("-applaunch 40"));
        assert!(!is_profile("--profile-directory=Default --app-id=abc"));
    }

    fn link(target: &str, args: &str) -> Shortcut {
        Shortcut {
            target: target.into(),
            args: args.into(),
            ..Shortcut::default()
        }
    }
    fn key(target: &str, args: &str) -> String {
        of_shortcut("C:\\Menu\\It.lnk", &link(target, args)).key
    }

    #[test]
    fn what_the_start_menu_hands_over_can_be_pinned() {
        assert_eq!(
            pinnable("::{4234D49B-0245-4DF3-B780-3893943456E1}\\Some.App_x1!App").as_deref(),
            Some("shell:AppsFolder\\Some.App_x1!App")
        );
        assert_eq!(pinnable("C:\\a.exe").as_deref(), Some("C:\\a.exe"));
        assert!(pinnable("::{645FF040-5081-101B-9F08-00AA002F954E}").is_some());
        for other in [
            "",
            "https://example.com",
            "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        ] {
            assert_eq!(pinnable(other), None, "{other}");
        }
    }

    #[test]
    fn a_program_is_the_same_from_its_shortcut_and_after_an_update() {
        let window = of("C:\\Apps\\Chat\\app-1.10.0\\Chat.exe").key;
        assert_eq!(window, "c:\\apps\\chat\\chat.exe");
        assert_eq!(key("C:\\Apps\\Chat\\app-1.9.0\\Chat.exe", ""), window);
        for args in [
            "--processStart Chat.exe",
            "--processStart \"Chat.exe\" --process-start-args x",
            "--processStart=Chat.exe",
        ] {
            assert_eq!(key("C:/Apps/Chat/Update.exe", args), window, "{args}");
        }
        assert_eq!(of("C:/Apps/Cider.exe").key, "c:\\apps\\cider.exe");
    }

    #[test]
    fn a_shortcut_that_asks_for_something_is_only_itself() {
        let itself = "c:\\menu\\it.lnk";
        assert_eq!(key("C:\\Steam\\steam.exe", "-applaunch 1145360"), itself);
        assert_eq!(key("C:\\Windows\\System32\\cmd.exe", "/k vars.bat"), itself);
        assert_eq!(key("C:\\Apps\\Update.exe", "--processStart"), itself);
        assert_eq!(key("", ""), itself);
        let game = of_shortcut("C:\\Menu\\It.lnk", &link("C:\\Steam\\steam.exe", "-x"));
        assert_eq!(game.folder, "c:\\steam");
    }

    #[test]
    fn a_store_app_is_its_package_wherever_it_is_named() {
        let package = "cidercollective.cider_a6qxe093bx5xj";
        let pinned = of("shell:AppsFolder\\CiderCollective.Cider_a6qxe093bx5xj!App");
        assert_eq!(pinned.key, package);
        assert_eq!(pinned.id, format!("{package}!app"));
        let exe = "C:\\Program Files\\WindowsApps\\CiderCollective.Cider_2.0.1_x64__a6qxe093bx5xj\\Cider.exe";
        assert_eq!(of(exe).key, package);
        assert_eq!(key(exe, ""), package);
        // Its window can be a frame of Windows'.
        let framed = WindowInfo {
            hwnd: 1,
            title: "Cider".into(),
            exe: "c:\\windows\\system32\\applicationframehost.exe".into(),
            app: String::new(),
            id: "CiderCollective.Cider_a6qxe093bx5xj!App".into(),
        };
        assert_eq!(of_window(&framed).key, package);
    }

    #[test]
    fn only_folders_named_after_a_version_are_left_out() {
        assert_eq!(version("app-1.4.2"), Some(vec![1, 4, 2]));
        assert_eq!(version("v2.0"), Some(vec![2, 0]));
        for other in ["Blender 4.1", "bin", "x64", "2024", "App.Name"] {
            assert_eq!(version(other), None, "{other}");
        }
        assert_eq!(
            unversioned("c:\\blender 4.1\\blender.exe"),
            "c:\\blender 4.1\\blender.exe"
        );
    }

    #[test]
    fn what_is_launched_reads_the_same_with_either_slash() {
        let empty = String::new();
        assert_eq!(
            launched("C:\\Apps\\A.exe"),
            ["c:/apps/a.exe".to_string(), empty.clone(), empty]
        );
    }
}
