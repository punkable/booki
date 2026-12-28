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
/// Its window, for who wants all of it.
pub async fn rgb_open() -> Result<(), String> {
    util::blocking(|| {
        let path = executable("openrgb")?;
        apps::launch(&path.to_string_lossy(), &["--gui".into()])
    })
    .await?
}

// ───────────────────── Lighting (OpenRGB) ─────────────────────

/// The profiles saved in OpenRGB, by name.
pub async fn rgb_profiles() -> Result<Vec<String>, String> {
    util::blocking(|| {
        executable("openrgb")?;
        let mut names: Vec<String> = rgb_dirs().iter().flat_map(|dir| rgb_saved(dir)).collect();
        names.sort_by_key(|n| crate::util::plain(n));
        names.dedup();
        Ok(names)
    })
    .await?
}

/// What is saved in a folder of OpenRGB. Up to its 0.9 each profile is a file
/// with its name; from its 1.0 on, one of JSON in a folder of theirs, which says
/// its name inside: a file cannot be called as anything is.
fn rgb_saved(dir: &Path) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Saved {
        profile_name: String,
    }
    /// All the lights of a PC, one by one, are some hundreds of KB.
    const LARGEST: u64 = 16 * 1024 * 1024;
    let files = |dir: &Path, kind: &'static str| {
        let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
        all.map(|file| file.path()).filter(move |path| {
            path.extension()
                .is_some_and(|is| is.eq_ignore_ascii_case(kind))
        })
    };
    let old = files(dir, "orp").filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()));
    let new = files(&dir.join("profiles"), "json").filter_map(|path| {
        let mut text = Vec::new();
        let file = std::fs::File::open(path).ok()?;
        file.take(LARGEST).read_to_end(&mut text).ok()?;
        let saved: Saved = serde_json::from_slice(&text).ok()?;
        Some(saved.profile_name).filter(|name| !name.is_empty())
    });
    old.chain(new).collect()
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
                if !rgb_dirs().iter().any(|dir| rgb_saved(dir).contains(&name)) {
                    return Err("choose an OpenRGB profile".into());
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
    fn the_profiles_of_every_openrgb_are_found_by_the_name_they_have_there() {
        let dir = std::env::temp_dir().join(format!("booki-rgb-{}", std::process::id()));
        let new = dir.join("profiles");
        std::fs::create_dir_all(&new).unwrap();
        for (file, text) in [
            ("Old one.orp", "OPENRGB_PROFILE"),
            // The one that 1.0 left behind when it took it in.
            ("Night.orp.bak", "OPENRGB_PROFILE"),
            ("OpenRGB.json", r#"{"Theme":{"theme":"dark"}}"#),
            (
                "profiles/Night_ red.json",
                r#"{"profile_name":"Night: red","controllers":[{"name":"Keys"}]}"#,
            ),
            ("profiles/No name.json", r#"{"controllers":[]}"#),
            ("profiles/Cut short.json", r#"{"profile_name":"Cut"#),
        ] {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let mut found = super::rgb_saved(&dir);
        found.sort();
        assert_eq!(found, ["Night: red", "Old one"]);
        std::fs::remove_dir_all(&new).unwrap();
        assert_eq!(super::rgb_saved(&dir), ["Old one"], "one of before its 1.0");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(super::rgb_saved(&dir).is_empty());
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
