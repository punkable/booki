//! The open windows and whose each one is, for the running dots and the window
//! pickers. Windows announces every window and title change on the PC; this
//! looks once per burst and tells the dock only when something is different.
use crate::config::{self, PinnedApp};
use crate::programs::{self, Program};
use crate::win::{self, WindowInfo};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

static WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
/// At most one look per this long: a terminal can change its title many times
/// a second.
const BURST: Duration = Duration::from_millis(900);

#[derive(Serialize, Clone, PartialEq, Default)]
pub(crate) struct Open {
    /// From the front one to the one at the back.
    windows: Vec<WindowInfo>,
    /// Pin id → its windows, in that order.
    pins: BTreeMap<String, Vec<isize>>,
}

struct Pin {
    id: String,
    name: String,
    program: Program,
}

/// Every app of the bar and its groups.
fn app_pins(pins: &[PinnedApp]) -> Vec<Pin> {
    pins.iter()
        .flat_map(|pin| match pin.kind.as_str() {
            "group" => app_pins(&pin.children),
            "app" => vec![Pin {
                id: pin.id.clone(),
                name: pin.name.clone(),
                program: programs::of(&pin.path),
            }],
            _ => Vec::new(),
        })
        .collect()
}

/// `name` in `title` as whole words. Short names are in too many titles.
fn says(title: &str, name: &str) -> bool {
    let (title, name) = (title.to_lowercase(), name.trim().to_lowercase());
    name.chars().count() >= 4
        && title.match_indices(&name).any(|(at, _)| {
            let before = title[..at].chars().next_back();
            let after = title[at + name.len()..].chars().next();
            !before.into_iter().chain(after).any(char::is_alphanumeric)
        })
}

/// Whose each window is. As on the taskbar, the id it declares comes first,
/// then the program it runs. A pin left without any (a shortcut that only
/// starts something else) is looked for by file and by title, among the
/// windows that are not another pin's.
fn owners(pins: &[Pin], windows: &[WindowInfo]) -> BTreeMap<String, Vec<isize>> {
    let seen: Vec<Program> = windows.iter().map(programs::of_window).collect();
    let mut own: Vec<Vec<usize>> = vec![Vec::new(); pins.len()];
    let mut taken = vec![false; windows.len()];
    for (w, window) in seen.iter().enumerate() {
        let whose = |mine: &dyn Fn(&Program) -> bool| -> Vec<usize> {
            (0..pins.len())
                .filter(|&p| mine(&pins[p].program))
                .collect()
        };
        let mut found = whose(&|pin| !pin.id.is_empty() && pin.id == window.id);
        if found.is_empty() {
            found = whose(&|pin| {
                // One package can hold several apps, like Mail and Calendar.
                let sibling = pin.id.contains('!') && window.id.contains('!');
                !pin.key.is_empty() && pin.key == window.key && !sibling
            });
        }
        taken[w] = !found.is_empty();
        for p in found {
            own[p].push(w);
        }
    }
    for (pin, own) in pins.iter().zip(&mut own).filter(|(_, own)| own.is_empty()) {
        let Program { key, folder, .. } = &pin.program;
        // A web app runs in the browser its shortcut starts.
        let free = |&w: &usize| !taken[w] || (!folder.is_empty() && *folder == seen[w].folder);
        let file = |&w: &usize| {
            let file = programs::file_name(key);
            file.ends_with(".exe")
                && programs::file_name(&windows[w].exe).eq_ignore_ascii_case(file)
        };
        own.extend((0..windows.len()).filter(free).filter(file));
        if own.is_empty() {
            let titled = |&w: &usize| says(&windows[w].title, &pin.name);
            own.extend((0..windows.len()).filter(free).filter(titled));
        }
    }
    let mut all: BTreeMap<String, Vec<isize>> = BTreeMap::new();
    for (pin, own) in pins.iter().zip(own).filter(|(_, own)| !own.is_empty()) {
        let handles = all.entry(pin.id.clone()).or_default();
        for hwnd in own.into_iter().map(|w| windows[w].hwnd) {
            if !handles.contains(&hwnd) {
                handles.push(hwnd);
            }
        }
    }
    all
}

fn look() -> Open {
    let windows = win::list_windows();
    let pins = owners(&app_pins(&config::snapshot().pinned), &windows);
    Open { windows, pins }
}

#[tauri::command]
pub(crate) async fn open_apps() -> Open {
    crate::util::blocking(look).await.unwrap_or_default()
}

pub(crate) fn refresh() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().map(|tx| tx.send(()));
    }
}

/// Whether the dock is out, asked straight to Windows.
pub(crate) fn dock_shown(app: &AppHandle) -> bool {
    if crate::bar::here() {
        return crate::bar::out();
    }
    #[cfg(windows)]
    {
        static DOCK: OnceLock<isize> = OnceLock::new();
        win::window_visible(*DOCK.get_or_init(|| {
            app.get_webview_window("dock")
                .and_then(|dock| dock.hwnd().ok())
                .map_or(0, |hwnd| hwnd.0 as isize)
        }))
    }
    #[cfg(not(windows))]
    {
        app.get_webview_window("dock")
            .is_some_and(|dock| dock.is_visible().unwrap_or(false))
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if WAKE.set(Mutex::new(tx)).is_err() {
        return;
    }
    // Another pin, or another path for one, can have windows already.
    let changes = config::changes();
    std::thread::spawn(move || {
        while changes.recv().is_ok() {
            refresh();
        }
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last: Option<Open> = None;
        loop {
            #[cfg(windows)]
            let announced = win::system_events::WINDOWS.load(std::sync::atomic::Ordering::Relaxed);
            #[cfg(not(windows))]
            let announced = false;
            let recovery = Duration::from_secs(if announced { 30 } else { 5 });
            if rx.recv_timeout(recovery) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            // A tucked dock shows no dots; it asks for the list as it comes out.
            if dock_shown(&app) {
                let open = look();
                if last.as_ref() != Some(&open) {
                    let _ = app.emit("booki://windows-changed", open.clone());
                    last = Some(open);
                }
            } else {
                last = None;
            }
            std::thread::sleep(BURST);
            // Everything announced meanwhile is one more look, not many.
            let more = rx.try_iter().count() > 0;
            if more {
                refresh();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(hwnd: isize, title: &str, exe: &str, id: &str) -> WindowInfo {
        WindowInfo {
            hwnd,
            title: title.into(),
            exe: exe.to_lowercase(),
            app: String::new(),
            id: id.into(),
        }
    }
    fn pin(id: &str, name: &str, program: Program) -> Pin {
        Pin {
            id: id.into(),
            name: name.into(),
            program,
        }
    }
    fn at(id: &str, name: &str, path: &str) -> Pin {
        pin(id, name, programs::of(path))
    }
    /// A shortcut that starts something else and says little.
    fn starter(id: &str, name: &str, folder: &str) -> Pin {
        let program = Program {
            key: format!("c:\\menu\\{id}.lnk"),
            folder: folder.into(),
            ..Program::default()
        };
        pin(id, name, program)
    }
    fn whose(pins: &[Pin], windows: &[WindowInfo], id: &str) -> Vec<isize> {
        owners(pins, windows).remove(id).unwrap_or_default()
    }

    #[test]
    fn a_program_has_its_windows_whatever_they_are_called() {
        let windows = [
            window(3, "Artist – Song", "C:\\Apps\\Spotify\\Spotify.exe", ""),
            window(1, "Spotify – Web Player", "C:\\Chrome\\chrome.exe", ""),
            window(2, "Artist – Song", "C:\\Apps\\Spotify\\Spotify.exe", ""),
        ];
        let spotify = || at("s", "Spotify", "C:/Apps/Spotify/Spotify.exe");
        assert_eq!(whose(&[spotify()], &windows, "s"), [3, 2]);
        // Installed elsewhere, it is still told by its file.
        let moved = at("s", "Music", "D:\\Portable\\SPOTIFY.EXE");
        assert_eq!(whose(&[moved], &windows, "s"), [3, 2]);
    }

    #[test]
    fn the_title_is_a_last_resort_and_never_takes_the_window_of_another_pin() {
        let windows = [
            window(1, "Hades", "C:\\Games\\Hades\\Hades.exe", ""),
            window(2, "Hades wiki – Chrome", "C:\\Chrome\\chrome.exe", ""),
        ];
        let game = || starter("h", "Hades", "c:\\steam");
        let chrome = at("c", "Chrome", "C:\\Chrome\\chrome.exe");
        assert_eq!(whose(&[game()], &windows, "h"), [1, 2]);
        assert_eq!(whose(&[game(), chrome], &windows, "h"), [1]);
    }

    #[test]
    fn a_web_app_is_told_from_its_browser() {
        let edge = "C:\\Edge\\msedge.exe";
        let browser = || at("e", "Edge", edge);
        // Declared, as Windows does it.
        let mut own = starter("y", "YouTube", "c:\\edge");
        own.program.id = "msedge._crx_abc".into();
        let windows = [
            window(1, "YouTube", edge, "MSEdge._crx_ABC"),
            window(2, "News", edge, "MSEdge"),
        ];
        let pins = [browser(), own];
        assert_eq!(whose(&pins, &windows, "y"), [1]);
        assert_eq!(whose(&pins, &windows, "e"), [2]);
        // Not declared: its title, in the browser it starts.
        let windows = [window(1, "YouTube", edge, ""), window(2, "News", edge, "")];
        let pins = [browser(), starter("y", "YouTube", "c:\\edge")];
        assert_eq!(whose(&pins, &windows, "y"), [1]);
    }

    #[test]
    fn two_apps_of_one_package_do_not_share_windows() {
        let frame = "C:\\Windows\\System32\\ApplicationFrameHost.exe";
        let mail = at("m", "Mail", "shell:AppsFolder\\ms.comm_8we!mail");
        let calendar = at("c", "Calendar", "shell:AppsFolder\\ms.comm_8we!calendar");
        let windows = [window(7, "Inbox", frame, "ms.comm_8we!mail")];
        let pins = [mail, calendar];
        assert_eq!(whose(&pins, &windows, "m"), [7]);
        assert!(whose(&pins, &windows, "c").is_empty());
    }

    #[test]
    fn only_apps_have_windows_also_inside_a_group() {
        let app = |id: &str, kind: &str, path: &str| -> PinnedApp {
            let pin =
                serde_json::json!({ "id": id, "name": "Notepad", "kind": kind, "path": path });
            serde_json::from_value(pin).unwrap()
        };
        let pins = app_pins(&[
            app("f", "folder", "C:\\Notepad"),
            app("t", "trash", ""),
            app("w", "widget", ""),
            PinnedApp {
                children: vec![app("n", "app", "C:\\Windows\\notepad.exe")],
                ..app("g", "group", "")
            },
        ]);
        let ids: Vec<&str> = pins.iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["n"]);
    }

    #[test]
    fn a_name_counts_as_whole_words_of_at_least_four_letters() {
        for (title, name, found) in [
            ("Codex app", "Code", false),
            ("Codex app", "Codex", true),
            ("My Codex", "Code", false),
            ("Mail - Inbox", "mail", true),
            ("Gmail - Inbox", "mail", false),
            ("Word", "Wor", false),
            ("Visual Studio (C++)", "Studio (C++)", true),
            ("Mi MÚSICA – Lista", "Música", true),
            ("", "Code", false),
        ] {
            assert_eq!(says(title, name), found, "{name} in {title}");
        }
    }
}
