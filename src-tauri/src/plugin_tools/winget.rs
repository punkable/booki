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
            let update = AppUpdate {
                name: cell(&row, 0),
                id: cell(&row, 1),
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
    util::blocking(|| {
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
        Ok(parse_winget(&output))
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
