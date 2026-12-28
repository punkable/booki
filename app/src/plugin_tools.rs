//! Deliberate plugin actions. No arbitrary executable, argument list or URL
//! can cross the bridge. All CLI output is bounded and children time out.
mod download;
mod process;
mod winget;
pub(crate) use download::*;
pub(crate) use process::*;
pub(crate) use winget::*;

use crate::{apps, plugins, util};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

fn executable(id: &str) -> Result<PathBuf, String> {
    plugins::executable(plugins::find(id).ok_or("unknown plugin")?)
        .ok_or("install the plugin first".into())
}
pub async fn plugin_open(id: String, profile: Option<String>) -> Result<(), String> {
    util::blocking(move || {
        let path = executable(&id)?;
        match id.as_str() {
            "openrgb" => match profile {
                Some(profile) => {
                    let file = Path::new(&profile);
                    if !file.is_absolute()
                        || !file.is_file()
                        || file
                            .extension()
                            .is_none_or(|ext| !ext.eq_ignore_ascii_case("orp"))
                    {
                        return Err("choose an OpenRGB .orp profile".into());
                    }
                    capture(&path, &["--profile", &profile], 60).map(|_| ())
                }
                None => apps::launch(&path.to_string_lossy(), &["--gui".into()]),
            },
            _ => Err("this plugin has no open action".into()),
        }
    })
    .await?
}

// ───────────────────── Lighting (OpenRGB) ─────────────────────

/// The profiles saved in OpenRGB (its .orp files), by name.
pub async fn rgb_profiles() -> Result<Vec<String>, String> {
    util::blocking(|| {
        executable("openrgb")?;
        let mut names: Vec<String> = rgb_dirs()
            .into_iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let orp = path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("orp"));
                orp.then(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))
                    .flatten()
            })
            .collect();
        names.sort_by_key(|n| crate::util::plain(n));
        names.dedup();
        Ok(names)
    })
    .await?
}

fn rgb_dirs() -> Vec<PathBuf> {
    let mut dirs_found = Vec::new();
    if let Some(app_data) = dirs::config_dir() {
        dirs_found.push(app_data.join("OpenRGB"));
    }
    if let Some(exe) = plugins::find("openrgb").and_then(plugins::executable) {
        if let Some(dir) = exe.parent() {
            dirs_found.push(dir.to_path_buf());
        }
    }
    dirs_found
}

/// Apply a saved OpenRGB profile by name, or turn every light off.
pub async fn rgb_apply(profile: Option<String>) -> Result<(), String> {
    util::blocking(move || {
        let name = profile.clone().unwrap_or_default();
        let openrgb = executable("openrgb")?;
        // Open, it is told; shut, it is started for it.
        let told = |name: Option<&str>| crate::kin::lamps::put(name).is_ok();
        match profile {
            Some(name) => {
                let known = rgb_dirs()
                    .into_iter()
                    .any(|d| d.join(format!("{name}.orp")).is_file());
                if name.contains(['/', '\\', ':']) || !known {
                    return Err("choose an OpenRGB .orp profile".into());
                }
                if told(Some(&name)) {
                    Ok(())
                } else {
                    capture(&openrgb, &["--noautoconnect", "--profile", &name], 60).map(|_| ())
                }
            }
            None if told(None) => Ok(()),
            None => capture(
                &openrgb,
                &["--noautoconnect", "--mode", "static", "--color", "000000"],
                60,
            )
            .map(|_| ()),
        }?;
        // Its card says which one is on. None is dark.
        if let Err(error) = crate::snapshot::write(&rgb_file(), &name) {
            log::warn!("The lighting profile was not remembered: {error}");
        }
        crate::bar::hear(crate::bar::News::Lights(rgb_last()));
        Ok(())
    })
    .await?
}

fn rgb_file() -> std::path::PathBuf {
    crate::config::config_dir().join("rgb-profile.txt")
}

/// The profile put on last from Booki; empty: out. None: none was.
pub(crate) fn rgb_now() -> Option<String> {
    std::fs::read_to_string(rgb_file()).ok()
}

/// The profile put on last from Booki, as its card says it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn rgb_last() -> String {
    match std::fs::read_to_string(rgb_file()) {
        Ok(name) if name.is_empty() => {
            let words = crate::native_text::current();
            crate::bar::word(words, "rgb.off").into()
        }
        Ok(name) => name,
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod download_tests {
    use super::{parse_winget, progress_line, reserved_name};
    #[test]
    fn winget_table_is_read_by_columns_in_any_language() {
        let text = "Nombre              Id                       Versión   Disponible Origen\r\n\
-----------------------------------------------------------------------------\r\n\
Mozilla Firefox     Mozilla.Firefox          130.0     131.0.2    winget\r\n\
7-Zip 23.01 (x64)   7zip.7zip                23.01     24.08      winget\r\n\
微信                Tencent.WeChat           3.9.1     3.9.12     winget\r\n\
2 actualizaciones disponibles.\r\n";
        let list = parse_winget(text);
        assert_eq!(list.len(), 3);
        // Its two letters take the place of four.
        assert_eq!((&*list[2].name, &*list[2].id), ("微信", "Tencent.WeChat"));
        assert_eq!(list[2].available, "3.9.12");
        assert_eq!(list[0].id, "Mozilla.Firefox");
        assert_eq!(list[1].name, "7-Zip");
        assert_eq!(list[1].available, "24.08");
        assert!(parse_winget("No installed package found matching input criteria.").is_empty());
    }
    #[test]
    fn device_names_are_not_file_names() {
        assert!(reserved_name("CON") && reserved_name("nul.txt") && reserved_name("com3.log"));
        assert!(
            !reserved_name("report.pdf")
                && !reserved_name("COMMA.txt")
                && !reserved_name("console")
        );
    }
    #[test]
    fn progress_lines_give_percent_and_title() {
        assert_eq!(
            progress_line("booki:  42.3%|A video"),
            Some((42.3, "A video".into()))
        );
        assert_eq!(progress_line("booki:100%|"), Some((100.0, String::new())));
        assert_eq!(progress_line("[youtube] abc: Downloading"), None);
    }
}
