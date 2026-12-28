//! App updates, through Windows' own package manager.
use super::*;
use std::sync::mpsc::RecvTimeoutError;

/// winget: nothing installed matches, so there is nothing to update.
pub(super) const WINGET_NO_PACKAGES: u32 = 0x8A15_0014;

/// winget: it lists the update but can't apply it.
pub(super) const WINGET_NOT_APPLICABLE: u32 = 0x8A15_002B;

/// winget: the program is open, there is no internet, and it is done but for
/// starting Windows again.
const WINGET_IN_USE: u32 = 0x8A15_0101;
const WINGET_NO_NETWORK: u32 = 0x8A15_0107;
const WINGET_RESTART: u32 = 0x8A15_0109;

/// How far a line of winget says that a download is: "12.0 MB / 48.2 MB", or
/// "24%". It writes them one over another.
pub(super) fn part_of(line: &str) -> Option<f32> {
    let number = |text: &str| -> Option<f32> { text.replace(',', ".").parse().ok() };
    let words: Vec<&str> = line.split_whitespace().collect();
    let size = |at: usize| -> Option<f32> {
        let unit = match *words.get(at + 1)? {
            "B" => 1.0 / 1024.0,
            "KB" => 1.0,
            "MB" => 1024.0,
            "GB" => 1024.0 * 1024.0,
            _ => return None,
        };
        Some(number(words.get(at)?)? * unit)
    };
    let slash = words.iter().position(|word| *word == "/");
    let sizes = slash
        .and_then(|at| at.checked_sub(2).zip(Some(at + 1)))
        .and_then(|(from, to)| size(from).zip(size(to)));
    if let Some((had, whole)) = sizes.filter(|(_, whole)| *whole > 0.0) {
        return Some((had / whole).clamp(0.0, 1.0));
    }
    let percent = words.iter().rev().find_map(|word| word.strip_suffix('%'))?;
    Some((number(percent)? / 100.0).clamp(0.0, 1.0))
}

/// The program that shows every package manager together, if it is here.
pub(crate) fn unigetui() -> Option<String> {
    let of = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let all = [
        dirs::data_local_dir().map(|folder| folder.join("Programs")),
        of("ProgramFiles"),
        of("ProgramFiles(x86)"),
    ];
    let mut all = all.into_iter().flatten().flat_map(|folder| {
        ["UniGetUI/UniGetUI.exe", "WingetUI/UniGetUI.exe"].map(|file| folder.join(file))
    });
    let found = all.find(|file| file.is_file())?;
    Some(found.to_string_lossy().replace('\\', "/"))
}

/// The App Installer alias belongs to Windows, not Booki's plugin folder.
pub(super) fn winget() -> Result<PathBuf, String> {
    let path = dirs::data_local_dir()
        .ok_or("no local app data folder")?
        .join("Microsoft/WindowsApps/winget.exe");
    // An App Execution Alias cannot be opened as a file; ask for its link.
    if std::fs::symlink_metadata(&path).is_ok() {
        Ok(path)
    } else {
        Err("Install Microsoft App Installer to use winget".into())
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct AppUpdate {
    pub name: String,
    pub id: String,
    pub current: String,
    pub available: String,
    /// A part of Windows or of other programs, not something anyone opens.
    pub component: bool,
    /// The app in the Start menu, for its icon and to know it on the dock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

fn is_component(id: &str) -> bool {
    const PARTS: [&str; 14] = [
        "microsoft.vcredist",
        "microsoft.dotnet",
        "microsoft.vclibs",
        "microsoft.ui.xaml",
        "microsoft.windowsappruntime",
        "microsoft.edgewebview2runtime",
        "microsoft.directx",
        "microsoft.xnaredist",
        "microsoft.appinstaller",
        "microsoft.visualstudio.2022.buildtools",
        "nvidia.physx",
        "python.launcher",
        "openal.openal",
        "oracle.javaruntimeenvironment",
    ];
    let id = id.to_ascii_lowercase();
    PARTS.iter().any(|part| id.starts_with(part))
}

/// "OpenCode 2.4.2", "Cursor (User)" and "LocalSend versión 1.17.0" are
/// OpenCode, Cursor and LocalSend.
fn plain_name(name: &str) -> String {
    let versioned = |word: &str| {
        let digits = word.trim_start_matches(['v', 'V']);
        digits.starts_with(|c: char| c.is_ascii_digit())
            && digits.contains('.')
            && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    let mut words: Vec<&str> = name
        .split_whitespace()
        .take_while(|word| !word.starts_with('('))
        .collect();
    while words.len() > 1
        && words
            .last()
            .is_some_and(|word| versioned(word) || *word == "-")
    {
        words.pop();
    }
    if words.len() > 1
        && words.last().is_some_and(|word| {
            let word = word.to_lowercase();
            word.starts_with("versi") || word.starts_with("versã")
        })
    {
        words.pop();
    }
    if words.is_empty() {
        name.to_string()
    } else {
        words.join(" ")
    }
}

/// Which app of the Start menu each one is.
fn find_apps(updates: &mut [AppUpdate], apps: &[(String, String)]) {
    let known: Vec<(String, &String)> = apps
        .iter()
        .map(|(name, path)| (plain_name(name).to_lowercase(), path))
        .collect();
    for update in updates.iter_mut().filter(|update| !update.component) {
        let name = update.name.to_lowercase();
        update.path = known
            .iter()
            .find(|(app, _)| *app == name)
            .map(|(_, path)| (*path).clone());
    }
}

/// A line as the console has it: a letter of Chinese, Japanese or Korean takes
/// two places, and what comes after it would be read out of its column.
fn places(line: &str) -> Vec<char> {
    let wide = |c: char| {
        matches!(u32::from(c),
            0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff
            | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x1f300..=0x1faff
            | 0x20000..=0x3fffd)
    };
    line.chars()
        .flat_map(|c| std::iter::once(c).chain(wide(c).then_some('\0')))
        .collect()
}

/// The table `winget upgrade` prints, read by its header's column starts.
/// Works on any display language because it never matches header words,
/// only the dashed separator line and the column gaps above it.
pub(super) fn parse_winget(text: &str) -> Vec<AppUpdate> {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or(l))
        .collect();
    let Some(sep) = lines
        .iter()
        .position(|l| l.trim_start().starts_with("---") && l.trim().chars().all(|c| c == '-'))
    else {
        return Vec::new();
    };
    let Some(header) = sep.checked_sub(1).and_then(|i| lines.get(i)) else {
        return Vec::new();
    };
    // Column starts: each position where a header word begins.
    let chars = places(header);
    let mut starts = vec![0usize];
    let mut i = 1;
    while i < chars.len() {
        if chars[i] != ' ' && chars[i - 1] == ' ' {
            starts.push(i);
        }
        i += 1;
    }
    if starts.len() < 4 {
        return Vec::new();
    }
    let cell = |row: &[char], col: usize| -> String {
        let from = starts[col].min(row.len());
        let to = starts
            .get(col + 1)
            .copied()
            .unwrap_or(row.len())
            .min(row.len());
        let cell = row[from..to].iter().filter(|c| **c != '\0');
        cell.collect::<String>().trim().to_string()
    };
    lines[sep + 1..]
        .iter()
        .map(|l| places(l))
        .filter(|row| row.len() > starts[3])
        .filter_map(|row| {
            let (name, id) = (cell(&row, 0), cell(&row, 1));
            let component = is_component(&id);
            let update = AppUpdate {
                // Components differ by what is in brackets: x86 and x64.
                name: if component { name } else { plain_name(&name) },
                component,
                path: None,
                id,
                current: cell(&row, 2),
                available: cell(&row, 3),
            };
            (!update.id.is_empty() && !update.id.contains(' ') && !update.available.is_empty())
                .then_some(update)
        })
        .take(200)
        .collect()
}

pub(super) fn winget_args<'a>(base: &[&'a str]) -> Vec<&'a str> {
    let mut args = base.to_vec();
    args.extend(["--accept-source-agreements", "--disable-interactivity"]);
    args
}

/// Apps with an update, from winget (part of Windows' App Installer).
fn read_updates() -> Result<Vec<AppUpdate>, String> {
    let installed = crate::host::block_on(crate::app_catalog::list_installed_apps(None));
    let apps: Vec<(String, String)> = installed
        .into_iter()
        .flat_map(|group| group.items)
        .map(|item| (item.name, item.path))
        .collect();
    let output = capture(
        &winget()?,
        // Apps with an unknown installed version are left out: winget
        // lists them but then has "no applicable update" for them.
        &winget_args(&["upgrade"]),
        120,
    )
    .or_else(|e| {
        if failed_with(&e, WINGET_NO_PACKAGES) {
            Ok(String::new())
        } else {
            Err(e)
        }
    })?;
    let mut updates = parse_winget(&output);
    find_apps(&mut updates, &apps);
    Ok(updates)
}

/// Looking takes winget some seconds: twice a day is plenty.
const EVERY: Duration = Duration::from_secs(6 * 3600);
type Found = Result<Vec<AppUpdate>, String>;
/// Programs are put in place one at a time.
static UPDATE_TURN: Mutex<()> = Mutex::new(());
pub(super) fn updates_now() -> bool {
    matches!(
        UPDATE_TURN.try_lock(),
        Err(std::sync::TryLockError::WouldBlock)
    )
}

static LAST: Mutex<Option<(Instant, Found)>> = Mutex::new(None);

/// The last list, or a new one when it is older than `recent`. Whoever asks
/// while winget looks waits for the same answer.
fn updates(recent: Duration) -> Found {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, found)) = &*last {
        // What failed is tried again sooner.
        let recent = if found.is_ok() { recent } else { recent / 24 };
        if at.elapsed() < recent {
            return found.clone();
        }
    }
    let found = read_updates();
    *last = Some((Instant::now(), found.clone()));
    found
}
pub async fn app_updates(fresh: Option<bool>) -> Result<Vec<AppUpdate>, String> {
    let recent = if fresh.unwrap_or(false) {
        Duration::ZERO
    } else {
        EVERY
    };
    util::blocking(move || updates(recent)).await?
}

/// The ones still on offer: a dismissed one ("id@version") stays out until a
/// newer version of it appears.
fn on_offer(updates: &[AppUpdate], ignored: &[String]) -> usize {
    updates
        .iter()
        .filter(|update| !ignored.contains(&format!("{}@{}", update.id, update.available)))
        .count()
}

/// Look now and then while the updates widget is on the dock, and say so when
/// there are more than before.
pub(crate) fn watch_updates() {
    let changes = crate::config::changes();
    crate::util::quietly(move || {
        let mut before: Option<usize> = None;
        let mut told: Option<Found> = None;
        // At sign-in Windows is starting everything at once.
        let rush = crate::LAUNCHED_AT_LOGIN.load(Ordering::Relaxed);
        let mut due = Instant::now() + Duration::from_secs(if rush { 90 } else { 8 });
        loop {
            let cfg = crate::config::snapshot();
            let wanted = crate::config::has_widget(&cfg.pinned, "updates", &|_| true);
            if wanted && Instant::now() >= due {
                let found = updates(EVERY);
                if let Ok(list) = &found {
                    let count = on_offer(list, &cfg.ignored_updates);
                    if before.is_some_and(|before| count > before) {
                        crate::activity::note("updates", Vec::new(), count.to_string(), Vec::new());
                        let says = crate::bar::word(crate::native_text::current(), "up.found");
                        let note = crate::bar::Note::news(
                            "refresh",
                            says.replace("{n}", &count.to_string()),
                            crate::bar::for_updates(&cfg.pinned),
                        );
                        crate::bar::say(note.of("updates"));
                    }
                    before = Some(count);
                }
                due = Instant::now() + if found.is_ok() { EVERY } else { EVERY / 24 };
                if told.as_ref() != Some(&found) {
                    crate::bar::hear(crate::bar::News::Updates(found.clone().ok()));
                    told = Some(found);
                }
            }
            let woken = if wanted {
                changes.recv_timeout(due.saturating_duration_since(Instant::now()))
            } else {
                changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match woken {
                Ok(()) => while changes.try_recv().is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

/// Update one app by its winget id. `goes` hears how far its download is, and
/// None once it is being put in its place. What went wrong is one of a few
/// words that the person is told in theirs, or what winget said.
pub(crate) async fn app_update(
    id: String,
    mut goes: impl FnMut(Option<f32>) + Send + 'static,
) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-+".contains(c);
    if id.is_empty() || id.len() > 128 || !id.chars().all(plain) {
        return Err("unknown package".into());
    }
    util::blocking(move || {
        // One after another: a second one waits.
        let _turn = UPDATE_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let mut args = winget_args(&["upgrade", "--id", &id, "--exact"]);
        args.extend(["--silent", "--accept-package-agreements"]);
        let mut whole = false;
        let hears: LineSink = Box::new(move |line| {
            if let Some(part) = part_of(line) {
                whole = part >= 0.995;
                goes((!whole).then_some(part));
            } else if whole {
                // It says something else: the download is behind.
                whole = false;
                goes(None);
            }
        });
        let done = capture_lines(&winget()?, &args, 3600, Some(hears));
        done.map(|_| ()).map_err(|error| {
            for (code, why) in [
                (WINGET_NOT_APPLICABLE, "not-applicable"),
                (WINGET_IN_USE, "in-use"),
                (WINGET_NO_NETWORK, "offline"),
                (WINGET_RESTART, "restart"),
            ] {
                if failed_with(&error, code) {
                    return why.to_string();
                }
            }
            error
        })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_far_a_download_is_comes_from_what_winget_writes() {
        assert_eq!(
            part_of("  \u{2588}\u{2588}\u{2592}\u{2592}  12.0 MB / 48.0 MB"),
            Some(0.25)
        );
        assert_eq!(part_of("512 KB / 1.00 MB"), Some(0.5));
        assert_eq!(part_of("  \u{2588}\u{2592}  1,50 GB / 3,00 GB"), Some(0.5));
        assert_eq!(part_of("  \u{2588}\u{2592}  24%"), Some(0.24));
        for other in [
            "-",
            "Found Firefox [Mozilla.Firefox] Version 131.0",
            "a / b",
            "https://x/y",
            "/",
        ] {
            assert_eq!(part_of(other), None, "{other}");
        }
    }

    #[test]
    fn a_real_list_is_split_into_apps_and_components() {
        // Lines as winget prints them on a PC in Spanish.
        let row = |name: &str, id: &str, now: &str, new: &str| {
            format!("{name:<61}{id:<39}{now:<21}{new:<21}winget\r\n")
        };
        let text = row("Nombre", "Id", "Versión", "Disponible").replace("winget", "Origen")
            + &"-".repeat(148)
            + "\r\n"
            + &row("Cursor (User)", "Anysphere.Cursor", "3.27.22", "3.35.19")
            + &row(
                "LocalSend versión 1.17.0",
                "LocalSend.LocalSend",
                "1.17.0",
                "1.19.1",
            )
            + &row(
                "OpenCode 2.4.2",
                "Anomaly.OpenCode.Desktop",
                "2.4.2",
                "2.6.7",
            )
            + &row("7-Zip 23.01 (x64)", "7zip.7zip", "23.01", "24.08")
            + &row(
                "Microsoft Visual C++ v14 Redistributable (x64) - 14.50.35719",
                "Microsoft.VCRedist.2015+.x64",
                "14.50.35719.0",
                "14.52.37029.0",
            )
            + "5 actualizaciones disponibles.\r\n";
        let mut list = parse_winget(&text);
        find_apps(
            &mut list,
            &[
                ("Cursor".into(), "C:/Menu/Cursor.lnk".into()),
                ("OpenCode".into(), "C:/Menu/OpenCode.lnk".into()),
            ],
        );
        let brief: Vec<_> = list
            .iter()
            .map(|u| (u.name.as_str(), u.component, u.path.is_some()))
            .collect();
        assert_eq!(
            brief,
            [
                ("Cursor", false, true),
                ("LocalSend", false, false),
                ("OpenCode", false, true),
                ("7-Zip", false, false),
                (
                    "Microsoft Visual C++ v14 Redistributable (x64) - 14.50.35719",
                    true,
                    false
                ),
            ]
        );
    }

    #[test]
    fn no_list_can_end_the_dock() {
        let list = format!("Nombre             Id              Versión  Disponible Origen\r\n{}\r\nCursor (User) é    Anysphere.Curs… 3.27.22  3.35.19    winget\r\n漢字アプリ         Some.App        1.0      2.0        winget\r\n", "-".repeat(66));
        crate::util::batter::texts(&[&list, "  12.0 MB / 48.0 MB", "24%"], |text| {
            drop((parse_winget(text), part_of(text), plain_name(text)));
        });
    }
}
