//! Profile documents, protected copies and reversible deletion, independent of windows.
use crate::{config::Config, config_document, sealed, snapshot};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub(crate) fn profile_text(cfg: &Config) -> Result<String, String> {
    let mut doc = serde_json::to_value(cfg).map_err(|e| e.to_string())?;
    if let Some(obj) = doc.as_object_mut() {
        obj.remove("mediaTools");
    }
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}
#[test]
fn profile_omits_local_media_choices() {
    let mut cfg = Config::default();
    cfg.media_tools.folder = "private-recordings".into();
    cfg.media_tools.input = "microphone-id".into();
    let text = profile_text(&cfg).unwrap();
    assert!(
        !text.contains("mediaTools")
            && !text.contains("private-recordings")
            && !text.contains("microphone-id")
    );
    assert!(serde_json::from_str::<Config>(&text).is_ok());
}
pub static LOCK: Mutex<()> = Mutex::new(());

/// A profile has a dock, its notes and its tasks: it is kept encrypted.
pub(crate) fn keep_shut(path: &Path, text: &str) -> Result<(), String> {
    snapshot::write_bytes(path, &sealed::shut(text.as_bytes())?)
}

/// The ones of a version before 2.2.3, and those that were deleted.
pub(crate) fn seal(root: &Path) {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    sealed::seal_folder(root);
    for one in fs::read_dir(root.join("deleted"))
        .into_iter()
        .flatten()
        .flatten()
    {
        for name in ["profile.json", "profile.bak"] {
            sealed::seal(&one.path().join(name));
        }
    }
}

pub fn path(root: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let upper = name.to_ascii_uppercase();
    let device_number = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"));
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || device_number.is_some_and(|number| {
            matches!(
                number,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        });
    if name.is_empty()
        || name.chars().count() > 40
        || reserved
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err("BOOKI_PROFILE_NAME_INVALID".into());
    }
    Ok(root.join(format!("{name}.json")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub config: Config,
    pub recovered: bool,
}

pub fn preview(root: &Path, name: &str) -> Result<Preview, String> {
    let source = path(root, name)?;
    match config_document::read(&source) {
        Ok(config) => Ok(Preview {
            config,
            recovered: false,
        }),
        Err(primary) => config_document::read(&source.with_extension("bak"))
            .map(|config| Preview {
                config,
                recovered: true,
            })
            .map_err(|_| primary),
    }
}

/// Every new document has a complete recovery copy before it becomes visible.
pub fn copy(root: &Path, source: &str, destination: &str) -> Result<(), String> {
    let target = path(root, destination)?;
    if target.exists() || target.with_extension("bak").exists() {
        return Err("BOOKI_PROFILE_EXISTS".into());
    }
    let mut document = preview(root, source)?.config;
    document.last_profile = destination.trim().into();
    let text = profile_text(&document)?;
    keep_shut(&target.with_extension("bak"), &text)?;
    if let Err(error) = keep_shut(&target, &text) {
        let _ = fs::remove_file(target.with_extension("bak"));
        return Err(error);
    }
    Ok(())
}

/// Keep the profile in use equal to the live settings, so leaving it never
/// loses anything. The copy a person saved by hand before Booki did this is
/// put with the deleted profiles once, where Settings can restore it.
pub fn keep(root: &Path, live: &Config) -> Result<(), String> {
    let name = live.last_profile.trim();
    if name.is_empty() {
        return Ok(());
    }
    let target = path(root, name)?;
    // Deleted while it was in use: it stays deleted.
    if !target.exists() {
        return Ok(());
    }
    let mut next = live.clone();
    next.auto_saved = true;
    let text = profile_text(&next)?;
    if let Ok(saved) = config_document::read(&target) {
        let same = |c: &Config| {
            let mut c = c.clone();
            c.media_tools = Default::default();
            c.revision = 0;
            c.auto_saved = true;
            serde_json::to_value(c).ok()
        };
        if same(&saved) == same(&next) && saved.auto_saved {
            return Ok(());
        }
        if !saved.auto_saved && same(&saved) != same(&next) {
            archive(root, &free_name(root, name), &target)?;
        }
        // The last good version, should this write be cut short.
        let previous = profile_text(&saved)?;
        keep_shut(&target.with_extension("bak"), &previous)?;
    }
    keep_shut(&target, &text)
}

/// Rename that only changes letter case ("work" → "Work"). Windows file
/// names ignore case, so copy() sees the target as taken; move the files
/// through a temporary name instead.
pub fn rename_case(root: &Path, source: &str, destination: &str) -> Result<(), String> {
    preview(root, source)?; // the source must be a readable profile
    let from = path(root, source)?;
    let to = path(root, destination)?;
    for (a, b) in [
        (from.clone(), to.clone()),
        (from.with_extension("bak"), to.with_extension("bak")),
    ] {
        if a.exists() {
            let tmp = a.with_extension("renaming");
            fs::rename(&a, &tmp).map_err(|e| e.to_string())?;
            fs::rename(&tmp, &b).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    pub token: String,
    pub name: String,
}

fn deleted_path(root: &Path, token: &str) -> Result<PathBuf, String> {
    if token.is_empty()
        || token.len() > 100
        || !token.bytes().all(|c| c.is_ascii_digit() || c == b'-')
    {
        return Err("BOOKI_PROFILE_INVALID_RECOVERY".into());
    }
    Ok(root.join("deleted").join(token))
}

/// Put a complete copy of `source` with the deleted profiles, as `name`.
fn archive(root: &Path, name: &str, source: &Path) -> Result<String, String> {
    let token = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos(),
        std::process::id()
    );
    let destination = deleted_path(root, &token)?;
    fs::create_dir_all(&destination).map_err(|e| e.to_string())?;
    let result = (|| {
        let bytes = config_document::read_bytes(source).map_err(|e| e.to_string())?;
        snapshot::write_bytes(&destination.join("profile.json"), &sealed::shut(&bytes)?)?;
        let backup = source.with_extension("bak");
        if backup.exists() {
            snapshot::write_bytes(
                &destination.join("profile.bak"),
                &sealed::shut(&config_document::read_bytes(&backup)?)?,
            )?;
        }
        let metadata = Deleted {
            token: token.clone(),
            name: name.trim().into(),
        };
        snapshot::write(
            &destination.join("metadata.json"),
            &serde_json::to_string(&metadata).map_err(|e| e.to_string())?,
        )
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    prune_deleted(root, KEEP_DELETED);
    Ok(token)
}

/// `name` with the first number that is not taken, so a copy can be restored
/// beside the original.
fn free_name(root: &Path, name: &str) -> String {
    let base: String = name.trim().chars().take(36).collect();
    (2..100)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| path(root, candidate).is_ok_and(|p| !p.exists()))
        .unwrap_or(base)
}

pub fn delete(root: &Path, name: &str) -> Result<String, String> {
    let source = path(root, name)?;
    // Copy durably first. Failed archival never removes the original profile.
    let token = archive(root, name, &source)?;
    if let Err(error) = fs::remove_file(&source) {
        if let Ok(copy) = deleted_path(root, &token) {
            let _ = fs::remove_dir_all(copy);
        }
        return Err(error.to_string());
    }
    let _ = fs::remove_file(source.with_extension("bak"));
    Ok(token)
}

/// How many deleted profiles stay restorable. Older ones are removed so the
/// archive can't grow forever.
const KEEP_DELETED: usize = 10;

fn token_time(token: &str) -> u128 {
    token
        .split('-')
        .next()
        .and_then(|nanos| nanos.parse().ok())
        .unwrap_or(0)
}

/// Remove all but the `keep` newest deleted-profile archives.
fn prune_deleted(root: &Path, keep: usize) {
    let mut records = deleted(root);
    records.sort_by_key(|record| std::cmp::Reverse(token_time(&record.token)));
    for record in records.into_iter().skip(keep) {
        if let Ok(directory) = deleted_path(root, &record.token) {
            let _ = fs::remove_dir_all(directory);
        }
    }
}

pub fn deleted(root: &Path) -> Vec<Deleted> {
    let mut records = fs::read_dir(root.join("deleted"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| config_document::read_bytes(&entry.path().join("metadata.json")).ok())
        .filter_map(|bytes| serde_json::from_slice::<Deleted>(&bytes).ok())
        .collect::<Vec<_>>();
    records.sort_by(|a, b| b.token.cmp(&a.token));
    records
}

pub fn restore(root: &Path, token: &str) -> Result<String, String> {
    let directory = deleted_path(root, token)?;
    let metadata: Deleted = serde_json::from_slice(
        &config_document::read_bytes(&directory.join("metadata.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if metadata.token != token {
        return Err("BOOKI_PROFILE_INVALID_RECOVERY".into());
    }
    let destination = path(root, &metadata.name)?;
    if destination.exists() || destination.with_extension("bak").exists() {
        return Err("BOOKI_PROFILE_EXISTS".into());
    }
    let primary = directory.join("profile.json");
    let backup = directory.join("profile.bak");
    // Validate before restoring; unreadable archives stay available for recovery.
    let config = config_document::read(&primary).or_else(|_| config_document::read(&backup))?;
    let text = profile_text(&config)?;
    keep_shut(&destination.with_extension("bak"), &text)?;
    if let Err(error) = keep_shut(&destination, &text) {
        let _ = fs::remove_file(destination.with_extension("bak"));
        return Err(error);
    }
    let _ = fs::remove_dir_all(directory);
    Ok(metadata.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_profile_in_use_follows_the_settings() {
        let root = std::env::temp_dir().join(format!("booki-keep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = path(&root, "Work").unwrap();
        let by_hand = Config {
            theme: "light".into(),
            ..Config::default()
        };
        snapshot::write(&file, &serde_json::to_string(&by_hand).unwrap()).unwrap();
        let mut live = Config {
            last_profile: "Work".into(),
            theme: "dark".into(),
            ..Config::default()
        };
        keep(&root, &live).unwrap();
        assert_eq!(preview(&root, "Work").unwrap().config.theme, "dark");
        // The version saved by hand is still there to restore, once.
        assert_eq!(deleted(&root)[0].name, "Work 2");
        live.icon_size = 64;
        keep(&root, &live).unwrap();
        assert_eq!(preview(&root, "Work").unwrap().config.icon_size, 64);
        assert_eq!(deleted(&root).len(), 1);
        // Neither a deleted profile nor "no profile" creates a file.
        live.last_profile = "Gone".into();
        keep(&root, &live).unwrap();
        live.last_profile.clear();
        keep(&root, &live).unwrap();
        assert!(!path(&root, "Gone").unwrap().exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copies_and_deleted_profiles_preserve_preferences_and_do_not_overwrite_names() {
        let root = std::env::temp_dir().join(format!("booki-profiles-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let cfg = Config {
            theme: "light".into(),
            autostart: true,
            ..Config::default()
        };
        snapshot::write(
            &path(&root, "Work").unwrap(),
            &serde_json::to_string(&cfg).unwrap(),
        )
        .unwrap();
        copy(&root, "Work", "Study").unwrap();
        assert!(preview(&root, "Study").unwrap().config.autostart);
        assert!(copy(&root, "Work", "Study").is_err());
        let token = delete(&root, "Work").unwrap();
        assert!(!path(&root, "Work").unwrap().exists());
        assert_eq!(deleted(&root).len(), 1);
        assert_eq!(restore(&root, &token).unwrap(), "Work");
        assert_eq!(preview(&root, "Work").unwrap().config.theme, "light");
        assert!(path(&root, "../Work").is_err());
        assert!(path(&root, "CON").is_err());
        assert!(path(&root, "COM¹").is_err());
        assert!(path(&root, "LPT²").is_err());
        assert!(path(&root, "É".repeat(40).as_str()).is_ok());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn renaming_only_the_letter_case_keeps_the_profile() {
        let root = std::env::temp_dir().join(format!("booki-profiles-case-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let cfg = Config {
            theme: "light".into(),
            ..Config::default()
        };
        let text = serde_json::to_string(&cfg).unwrap();
        snapshot::write(&path(&root, "work").unwrap(), &text).unwrap();
        snapshot::write(&path(&root, "work").unwrap().with_extension("bak"), &text).unwrap();
        rename_case(&root, "work", "Work").unwrap();
        assert_eq!(preview(&root, "Work").unwrap().config.theme, "light");
        assert!(path(&root, "Work").unwrap().with_extension("bak").exists());
        assert!(rename_case(&root, "missing", "Missing").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn damaged_primary_recovers_and_restoration_collision_keeps_the_archive() {
        let root =
            std::env::temp_dir().join(format!("booki-profiles-recovery-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = path(&root, "Work").unwrap();
        let text = serde_json::to_string(&Config {
            autostart: true,
            ..Config::default()
        })
        .unwrap();
        snapshot::write(&source, "broken").unwrap();
        snapshot::write(&source.with_extension("bak"), &text).unwrap();
        assert!(preview(&root, "Work").unwrap().recovered);
        let token = delete(&root, "Work").unwrap();
        snapshot::write(&source, &text).unwrap();
        assert!(matches!(restore(&root, &token), Err(error) if error == "BOOKI_PROFILE_EXISTS"));
        assert_eq!(deleted(&root).len(), 1);
        fs::remove_file(&source).unwrap();
        restore(&root, &token).unwrap();
        assert!(!preview(&root, "Work").unwrap().recovered);
        assert!(preview(&root, "Work").unwrap().config.autostart);
        assert!(restore(&root, "../Work").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_the_newest_deleted_profiles_are_kept() {
        let root =
            std::env::temp_dir().join(format!("booki-profiles-prune-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let text = serde_json::to_string(&Config::default()).unwrap();
        let mut tokens = Vec::new();
        for i in 0..KEEP_DELETED + 3 {
            let name = format!("P{i}");
            snapshot::write(&path(&root, &name).unwrap(), &text).unwrap();
            tokens.push(delete(&root, &name).unwrap());
        }
        let kept: Vec<String> = deleted(&root).into_iter().map(|d| d.token).collect();
        assert_eq!(kept.len(), KEEP_DELETED);
        for newest in &tokens[3..] {
            assert!(kept.contains(newest));
        }
        for oldest in &tokens[..3] {
            assert!(!kept.contains(oldest));
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn oversized_archive_attempt_preserves_the_original() {
        let root = std::env::temp_dir().join(format!("booki-profiles-size-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = path(&root, "Large").unwrap();
        fs::File::create(&source)
            .unwrap()
            .set_len(16 * 1024 * 1024 + 1)
            .unwrap();
        assert!(delete(&root, "Large").is_err());
        assert!(source.exists());
        assert!(deleted(&root).is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
