//! Programs people already use, that Booki works with when they are here.
//!
//! Blip sends files to another device. The door it has for other programs is
//! its command in Explorer's menu, so that is the one used, in a process of its
//! own: the older menu loads other programs' code, and none of it belongs
//! inside the dock.
//!
//! Hex writes down what is said. Its command line starts and stops it, and says
//! what it is doing (`hex status --json`). It is only asked while there is
//! something to ask: Windows tells when it takes the microphone
//! (`capture_use`), and that is all there is to go by when it does not answer.
use crate::{app_catalog, util};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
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
pub(crate) async fn partner_status(id: String) -> Partner {
    util::blocking(move || match id.as_str() {
        "blip" => find_blip(),
        "hex" => find_hex(),
        "anarlog" => Partner {
            installed: crate::kin::meets::there(),
            path: None,
        },
        "godwit" => Partner {
            installed: crate::kin::post::there(),
            path: crate::kin::post::window().map(|path| path.to_string_lossy().into_owned()),
        },
        "openlogi" => Partner {
            installed: crate::kin::logi::there(),
            path: crate::kin::logi::window().map(|path| path.to_string_lossy().into_owned()),
        },
        _ => Partner::default(),
    })
    .await
    .unwrap_or_default()
}

/// Run a small program without a window; its exit code and what it printed.
pub(crate) fn run(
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

/// What Hex is at.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum Dictation {
    #[default]
    Idle,
    Listening,
    /// The person has finished, and the text is on its way.
    Writing,
}

/// What it answers to `hex status --json`. None: it does not know, or it says
/// it in a way this Booki has not learned.
fn doing(text: &str) -> Option<Dictation> {
    let told: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let capture = &told["capture"];
    match capture["state"].as_str()? {
        // For another program that uses it: nobody is dictating.
        "recording" | "transcribing" if capture["recording"] == "service" => Some(Dictation::Idle),
        "recording" => Some(Dictation::Listening),
        "transcribing" => Some(Dictation::Writing),
        "idle" => Some(Dictation::Idle),
        _ => None,
    }
}

fn ask_hex() -> Option<Dictation> {
    let args = ["status", "--json"];
    let (code, text) = run(&hex_cli()?, &args, None, Duration::from_secs(3)).ok()?;
    (code == 0).then(|| doing(&text)).flatten()
}

/// What is known of a dictation, and when it is worth asking again.
#[derive(Default)]
struct Ear {
    /// It has the microphone.
    mic: bool,
    is: Dictation,
    /// It said that it does nothing, with the microphone just taken.
    doubts: u8,
    writes_since: Option<Instant>,
}
impl Ear {
    /// The microphone says it first: it is seen at once.
    fn hold(&mut self, mic: bool) {
        if mic && !self.mic {
            self.is = Dictation::Listening;
            self.doubts = 0;
        }
        self.mic = mic;
    }
    fn told(&mut self, told: Option<Dictation>, now: Instant) {
        self.is = match told {
            // It takes the microphone a moment before it says so.
            Some(Dictation::Idle) if self.mic && self.doubts < 3 => {
                self.doubts += 1;
                return;
            }
            Some(is) => is,
            None if self.mic => Dictation::Listening,
            None => Dictation::Idle,
        };
        if self.is != Dictation::Writing {
            self.writes_since = None;
        } else if now - *self.writes_since.get_or_insert(now) > Duration::from_secs(120) {
            self.is = Dictation::Idle;
        }
    }
    fn again(&self) -> Option<Duration> {
        match self.is {
            Dictation::Idle => None,
            Dictation::Listening => Some(Duration::from_millis(900)),
            Dictation::Writing => Some(Duration::from_millis(300)),
        }
    }
}

enum Beat {
    Mic(bool),
    /// It was asked something from here.
    Look,
}
static EAR: Mutex<Option<Sender<Beat>>> = Mutex::new(None);

fn tell_ear(beat: Beat) {
    let mut ear = EAR.lock().unwrap_or_else(|e| e.into_inner());
    let sender = ear.get_or_insert_with(|| {
        let (sender, beats) = channel();
        util::quietly(move || {
            let mut ear = Ear::default();
            let mut shown = Dictation::Idle;
            let mut show = |is: Dictation| {
                if std::mem::replace(&mut shown, is) != is {
                    crate::bar::hear(crate::bar::News::Dictation(is));
                }
            };
            loop {
                let beat = match ear.again() {
                    None => beats.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    Some(wait) => beats.recv_timeout(wait),
                };
                match beat {
                    Ok(Beat::Mic(mic)) => ear.hold(mic),
                    Ok(Beat::Look) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                show(ear.is);
                ear.told(ask_hex(), Instant::now());
                show(ear.is);
            }
        });
        sender
    });
    let _ = sender.send(beat);
}

/// Who has the microphone now: whether Hex is one of them.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn microphone(apps: &[String]) {
    static WAS: Mutex<bool> = Mutex::new(false);
    let own = |app: &String| ["hex", "hex.exe"].contains(&app.to_lowercase().as_str());
    let is = apps.iter().any(own);
    let was = std::mem::replace(&mut *WAS.lock().unwrap_or_else(|e| e.into_inner()), is);
    if was != is {
        tell_ear(Beat::Mic(is));
    }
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
            Heard::Yes => {
                tell_ear(Beat::Look);
                return Ok(());
            }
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
                tell_ear(Beat::Look);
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
    fn what_hex_does_is_read_from_its_status() {
        let says = |state: &str, what: &str| {
            let all = format!(
                r#"{{"version":6,"status":"status","capture":{{"state":"{state}","recording":{what},"pending_jobs":0}}}}"#
            );
            doing(&all)
        };
        assert_eq!(says("idle", "null"), Some(Dictation::Idle));
        assert_eq!(
            says("recording", "\"dictation\""),
            Some(Dictation::Listening)
        );
        assert_eq!(says("transcribing", "null"), Some(Dictation::Writing));
        assert_eq!(says("recording", "\"service\""), Some(Dictation::Idle));
        assert_eq!(says("unknown", "null"), None);
        assert_eq!(doing("not running"), None);
        assert_eq!(doing(r#"{"version":7}"#), None);
    }

    #[test]
    fn a_dictation_is_followed_until_its_text_is_there() {
        let now = Instant::now();
        let mut ear = Ear::default();
        assert_eq!(ear.again(), None, "nothing to ask");
        ear.hold(true);
        assert_eq!(ear.is, Dictation::Listening, "at once");
        ear.told(Some(Dictation::Idle), now);
        assert_eq!(ear.is, Dictation::Listening, "it has only just begun");
        ear.told(Some(Dictation::Listening), now);
        ear.hold(false);
        ear.told(Some(Dictation::Writing), now);
        assert_eq!(ear.is, Dictation::Writing);
        ear.told(Some(Dictation::Idle), now);
        assert_eq!((ear.is, ear.again()), (Dictation::Idle, None));
        // One that keeps the microphone all day is not dictating all day.
        ear.hold(true);
        for _ in 0..4 {
            ear.told(Some(Dictation::Idle), now);
        }
        assert_eq!((ear.is, ear.again()), (Dictation::Idle, None));
        // It does not answer: as before, the microphone says it.
        let mut ear = Ear::default();
        ear.hold(true);
        ear.told(None, now);
        assert_eq!(ear.is, Dictation::Listening);
        ear.hold(false);
        ear.told(None, now);
        assert_eq!(ear.is, Dictation::Idle);
        // Nor is one that never ends believed for ever.
        ear.told(Some(Dictation::Writing), now);
        ear.told(Some(Dictation::Writing), now + Duration::from_secs(121));
        assert_eq!(ear.is, Dictation::Idle);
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
