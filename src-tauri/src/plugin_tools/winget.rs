//! App updates, through Windows' own package manager.
use super::*;

/// winget: nothing installed matches, so there is nothing to update.
pub(super) const WINGET_NO_PACKAGES: u32 = 0x8A15_0014;

/// winget: it lists the update but can't apply it.
pub(super) const WINGET_NOT_APPLICABLE: u32 = 0x8A15_002B;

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

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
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
    let chars: Vec<char> = header.chars().collect();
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
        row[from..to].iter().collect::<String>().trim().to_string()
    };
    lines[sep + 1..]
        .iter()
        .map(|l| l.chars().collect::<Vec<char>>())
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
#[tauri::command]
pub async fn app_updates() -> Result<Vec<AppUpdate>, String> {
    let apps: Vec<(String, String)> = crate::app_catalog::list_installed_apps(None)
        .await
        .into_iter()
        .flat_map(|group| group.items)
        .map(|item| (item.name, item.path))
        .collect();
    util::blocking(move || {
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
    })
    .await?
}

/// Update one app by its winget id, or every app when `id` is None.
#[tauri::command]
pub async fn app_update(id: Option<String>) -> Result<(), String> {
    if let Some(id) = &id {
        if id.is_empty()
            || id.len() > 128
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
        {
            return Err("unknown package".into());
        }
    }
    util::blocking(move || {
        static UPDATE_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = UPDATE_TURN
            .try_lock()
            .map_err(|_| "another plugin operation is in progress")?;
        let target: Vec<&str> = match &id {
            Some(id) => vec!["upgrade", "--id", id, "--exact"],
            None => vec!["upgrade", "--all"],
        };
        let mut args = winget_args(&target);
        args.extend(["--silent", "--accept-package-agreements"]);
        capture(&winget()?, &args, 3600).map(|_| ()).map_err(|e| {
            if failed_with(&e, WINGET_NOT_APPLICABLE) {
                "not-applicable".to_string()
            } else {
                e
            }
        })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
