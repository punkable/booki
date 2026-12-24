//! Programs people already use, that Booki works with when they are here.
//!
//! Blip sends files to another device. The door it has for other programs is
//! its command in Explorer's menu, so that is the one used, in a process of its
//! own: the older menu loads other programs' code, and none of it belongs
//! inside the dock.
//!
//! Hex writes down what is said. Its command line starts and stops it; whether
//! it is listening is seen in who uses the microphone (`capture_use`).
use crate::{app_catalog, util};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SEND_ARG: &str = "--send-with-blip";

#[derive(Serialize, Clone, Default)]
pub(crate) struct Partner {
    pub(crate) installed: bool,
    /// What opens it, for its icon and a click.
    path: Option<String>,
}

impl Partner {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn path(&self) -> Option<String> {
        self.path.clone()
    }
}

/// "BlipStudioInc.BlipApp_1.2.9.0_x64__eydxbjyejh39j", whatever its version.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn is_blip_package(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("blipstudioinc.")
}

/// What came of asking Blip to send.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Sent {
    /// Blip has taken over from here.
    Done,
    /// Its entry opens a list (people, devices): one of these. "" is a line.
    Choose(Vec<String>),
    /// No entry of Blip's for these files.
    Missing,
}

#[derive(Serialize, Deserialize)]
struct Errand {
    paths: Vec<String>,
    choice: Option<String>,
}

/// Is this the right-click entry of Blip? "Blip", "Send with &Blip…".
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn is_blip(label: &str) -> bool {
    label
        .replace('&', "")
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("blip"))
}

fn find_blip() -> Partner {
    let found = app_catalog::scan_installed_apps()
        .into_iter()
        .flat_map(|group| group.items)
        .find(|item| item.name.trim().eq_ignore_ascii_case("blip"));
    Partner {
        installed: found.is_some(),
        path: found.map(|item| item.path),
    }
}

fn hex_folder() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("hex"))
}

/// Its command line, where its installer puts it, or on the PATH.
fn hex_cli() -> Option<PathBuf> {
    let own = hex_folder()?.join("bin").join("hex.com");
    if own.is_file() {
        return Some(own);
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join("hex.com"))
        .find(|file| file.is_file())
}

fn find_hex() -> Partner {
    let Some(cli) = hex_cli() else {
        return Partner::default();
    };
    // Each version lives in a folder of its own: the newest is the one in use.
    let app = hex_folder()
        .and_then(|folder| std::fs::read_dir(folder.join("versions")).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|version| version.path().join("hex.exe"))
        .filter_map(|app| Some((std::fs::metadata(&app).ok()?.modified().ok()?, app)))
        .max()
        .map(|(_, app)| app);
    Partner {
        installed: true,
        path: Some(app.unwrap_or(cli).to_string_lossy().into_owned()),
    }
}

#[tauri::command]
pub(crate) async fn partner_status(id: String) -> Partner {
    util::blocking(move || match id.as_str() {
        "blip" => find_blip(),
        "hex" => find_hex(),
        _ => Partner::default(),
    })
    .await
    .unwrap_or_default()
}

/// Run a small program without a window; its exit code and what it printed.
fn run(
    program: &Path,
    args: &[&str],
    input: Option<&str>,
    limit: Duration,
) -> Result<(i32, String), String> {
    use std::io::{Read, Write};
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
    }
    let mut stdout = child.stdout.take().ok_or("no output pipe")?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            // What it printed is there by now, unless a program it started
            // keeps the pipe open: that one is not waited for.
            let ended = Instant::now();
            while !reader.is_finished() && ended.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(20));
            }
            let text = if reader.is_finished() {
                reader.join().unwrap_or_default()
            } else {
                String::new()
            };
            return Ok((status.code().unwrap_or(-1), text));
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the tool took too long".into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Hand files to Blip, as its right-click entry does. `choice` answers a
/// previous `Choose`.
#[tauri::command]
pub(crate) async fn blip_send(paths: Vec<String>, choice: Option<String>) -> Result<Sent, String> {
    util::blocking(move || {
        if paths.is_empty() || paths.len() > 200 {
            return Err("nothing to send".to_string());
        }
        for path in &paths {
            util::check_shell_path(path)?;
            if !Path::new(path).exists() {
                return Err(format!("not found: {path}"));
            }
        }
        // Its window may come to the front: the click was here.
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }
        let errand = serde_json::to_string(&Errand { paths, choice }).map_err(|e| e.to_string())?;
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let (_, text) = run(&me, &[SEND_ARG], Some(&errand), Duration::from_secs(25))?;
        let sent = serde_json::from_str(text.trim());
        if !matches!(sent, Ok(Sent::Done | Sent::Choose(_))) {
            log::warn!("Blip has no entry for these files, or did not answer");
        }
        sent.map_err(|_| "Blip did not answer".to_string())
    })
    .await?
}

/// The other end of `blip_send`: this process does the errand and ends.
/// Returns true when it was started for that.
pub fn run_errand() -> bool {
    if !std::env::args().any(|arg| arg == SEND_ARG) {
        return false;
    }
    // Menu entries expect a thread with OLE ready, until the last of them ends.
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::System::Ole::OleInitialize(None);
    }
    let mut text = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text);
    let sent = serde_json::from_str::<Errand>(&text)
        .map(|errand| crate::win::send_with_blip(&errand.paths, errand.choice.as_deref()))
        .unwrap_or(Sent::Missing);
    // Said before waiting: whoever asked need not wait for Blip's window.
    println!("{}", serde_json::to_string(&sent).unwrap_or_default());
    use std::io::Write;
    let _ = std::io::stdout().flush();
    if sent == Sent::Done {
        crate::win::let_menu_finish();
    }
    true
}

/// Hex's answer to a command line, from its exit code: 0 done, 3 not running.
#[derive(Debug, PartialEq)]
enum Heard {
    Yes,
    NotRunning,
    No,
}

fn heard(code: i32, text: &str) -> Heard {
    let refused = ["unavailable", "unsupported", "\"error\"", "refused"]
        .iter()
        .any(|word| text.contains(word));
    match code {
        0 if !refused => Heard::Yes,
        3 => Heard::NotRunning,
        _ if text.contains("not-running") => Heard::NotRunning,
        _ => Heard::No,
    }
}

/// Start dictating with Hex, or finish and let it write the text down.
#[tauri::command]
pub(crate) async fn dictate() -> Result<(), String> {
    util::blocking(|| {
        let cli = hex_cli().ok_or("Hex is not installed")?;
        // The text goes where the person was writing, not to the dock that was
        // just clicked.
        #[cfg(windows)]
        {
            let front = crate::win::system_events::LAST_FOREGROUND
                .load(std::sync::atomic::Ordering::Relaxed);
            if front != 0 {
                crate::win::focus_window(front);
            }
        }
        let toggle = || {
            run(
                &cli,
                &["dictation", "toggle", "--json"],
                None,
                Duration::from_secs(16),
            )
            .map(|(code, text)| (heard(code, &text), text))
        };
        let (answer, text) = toggle()?;
        match answer {
            Heard::Yes => return Ok(()),
            Heard::No => {
                log::warn!("hex refused: {}", text.trim());
                return Err("Hex refused".into());
            }
            Heard::NotRunning => {}
        }
        // Opening it takes a moment the first time: its model has to load.
        let _ = run(&cli, &["start"], None, Duration::from_secs(20))?;
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(500));
            if toggle()?.0 == Heard::Yes {
                return Ok(());
            }
        }
        Err("Hex refused".into())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blips_entry_is_told_from_others() {
        for label in ["Blip", "Send with &Blip…", "Enviar con Blip", "B&lip"] {
            assert!(is_blip(label), "{label}");
        }
        for label in ["Open", "Bliper", "Eclipse", "Enviar a", ""] {
            assert!(!is_blip(label), "{label}");
        }
        assert!(is_blip_package(
            "BlipStudioInc.BlipApp_1.2.9.0_x64__eydxbjyejh39j"
        ));
        assert!(!is_blip_package("Contoso.Blipper_1.0.0.0_x64__abc"));
    }

    #[test]
    fn hex_answers_are_understood() {
        assert_eq!(heard(0, "{\"status\":\"ok\"}"), Heard::Yes);
        assert_eq!(heard(0, ""), Heard::Yes);
        assert_eq!(heard(3, ""), Heard::NotRunning);
        assert_eq!(heard(1, "{\"status\":\"not-running\"}"), Heard::NotRunning);
        assert_eq!(heard(1, "{\"status\":\"control-unavailable\"}"), Heard::No);
        assert_eq!(heard(0, "{\"status\":\"unsupported\"}"), Heard::No);
        assert_eq!(heard(2, "usage"), Heard::No);
    }

    #[test]
    fn answers_travel_between_the_two_processes() {
        for sent in [
            Sent::Done,
            Sent::Missing,
            Sent::Choose(vec!["Ana".into(), "Mi móvil".into()]),
        ] {
            let text = serde_json::to_string(&sent).unwrap();
            assert_eq!(serde_json::from_str::<Sent>(&text).unwrap(), sent);
        }
    }
}
