//! Dock profiles: full config snapshots the user can switch between with one
//! click (e.g. "Trabajo" / "Gaming"). Stored as %APPDATA%\Booki\profiles\{name}.json.

use super::*;

// Every command here takes the profile lock and writes to disk, so it runs on
// the blocking pool: a switch holds that lock while it moves windows on the UI
// thread, which must never be waiting for it.

pub(crate) fn profiles_dir() -> std::path::PathBuf {
    config::config_dir().join("profiles")
}

/// Sanitized file path for a profile name (no separators/dots → no traversal).
pub(crate) fn profile_file(name: &str) -> Result<std::path::PathBuf, String> {
    profile_store::path(&profiles_dir(), name)
}
pub(crate) async fn profile_list() -> Vec<String> {
    util::blocking(names).await.unwrap_or_default()
}

/// The first things of the dock of each, to know it by: their names, their
/// paths and what they are.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn seen_small() -> Vec<Small> {
    let live = config::snapshot();
    let of = |name: String| {
        let kept = (name != live.last_profile)
            .then(|| profile_store::preview(&profiles_dir(), &name).ok())
            .flatten();
        let pins = kept.map_or_else(|| live.pinned.clone(), |kept| kept.config.pinned);
        let some = pins
            .into_iter()
            .filter(|pin| matches!(pin.kind.as_str(), "app" | "folder"));
        let faces = some.take(4).map(|pin| (pin.name, pin.path, pin.kind));
        Small {
            name,
            faces: faces.collect(),
        }
    };
    names().into_iter().map(of).collect()
}

/// A profile in a list.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Small {
    pub name: String,
    pub faces: Vec<(String, String, String)>,
}

pub(crate) fn names() -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(profiles_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort_by_key(|n| crate::util::plain(n));
    names
}

/// Point the switching rules at a renamed profile; without this automatic
/// switching looks for the old name and silently stops.
fn rename_in_rules(rules: &mut config::ProfileRules, old: &str, new: &str) -> bool {
    let mut changed = false;
    for name in [
        &mut rules.monitor_profile,
        &mut rules.schedule_profile,
        &mut rules.game_profile,
        &mut rules.headphones_profile,
        &mut rules.other_profile,
    ] {
        if name == old {
            *name = new.to_string();
            changed = true;
        }
    }
    changed
}

/// The settings that point at a profile by name follow its new name.
fn follow_rename(old: &str, new: &str) -> Result<(), String> {
    let live = config::load();
    let mut patch = serde_json::Map::new();
    if live.last_profile == old {
        patch.insert("lastProfile".into(), new.into());
    }
    let mut rules = live.profile_rules;
    if rename_in_rules(&mut rules, old, new) {
        let rules = serde_json::to_value(rules).map_err(|e| e.to_string())?;
        patch.insert("profileRules".into(), rules);
    }
    if !patch.is_empty() {
        config::patch(patch.into())?;
    }
    Ok(())
}

/// Snapshot the CURRENT config under the given name (overwrites), and mark it
/// as the active profile.
pub(crate) async fn profile_save(name: String, overwrite: Option<bool>) -> Result<(), String> {
    util::blocking(move || profile_save_now(name, overwrite)).await?
}

fn profile_save_now(name: String, overwrite: Option<bool>) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let path = profile_file(&name)?;
    if (path.exists() || path.with_extension("bak").exists()) && overwrite != Some(true) {
        return Err("BOOKI_PROFILE_EXISTS".into());
    }
    std::fs::create_dir_all(profiles_dir()).map_err(|e| e.to_string())?;
    let mut cfg = config::load();
    cfg.last_profile = name.trim().to_string();
    cfg.auto_saved = true;
    let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    let backup = path.with_extension("bak");
    let previous = config_document::read(&path)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok());
    // A corrupt snapshot must never replace a valid recovery copy.
    if let Some(previous) = previous {
        profile_store::keep_shut(&backup, &previous)?;
    } else if !backup.exists() {
        profile_store::keep_shut(&backup, &text)?;
    }
    profile_store::keep_shut(&path, &text)?;
    config::patch(serde_json::json!({ "lastProfile": cfg.last_profile }))?;
    crate::bar::look_again();
    Ok(())
}

/// How the profile is called that is made for a dock that has none.
fn called(first: &str, all: &[String], other: &str) -> Option<String> {
    let mut names =
        std::iter::once(first.to_string()).chain((2..99).map(|nth| format!("{first} {nth}")));
    names.find(|name| {
        !name.eq_ignore_ascii_case(other) && !all.iter().any(|one| one.eq_ignore_ascii_case(name))
    })
}

/// Where the dock there is stays when `other` is put on: in its own profile, or
/// in one made for it when it has none, or was deleted while in use. Says which.
fn stays(other: &str, first: &str) -> Result<String, String> {
    let (live, all) = (config::load(), names());
    if all.contains(&live.last_profile) {
        let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
        profile_store::keep(&profiles_dir(), &live)?;
        return Ok(live.last_profile);
    }
    let name = called(first, &all, other).ok_or("BOOKI_PROFILE_EXISTS")?;
    profile_save_now(name.clone(), None)?;
    Ok(name)
}

/// Another profile, as the dock is now, and in use: what it was before stays in
/// its own, that is made if it had none and called `first`. Says which it is.
pub(crate) fn begin(name: &str, first: &str) -> Result<String, String> {
    if names().iter().any(|one| one.eq_ignore_ascii_case(name)) {
        return Err("BOOKI_PROFILE_EXISTS".into());
    }
    let before = stays(name, first)?;
    profile_save_now(name.into(), None)?;
    Ok(before)
}

/// A profile that is put on by itself: by a rule, at an hour. Nobody chose it,
/// so there is always one to go back to. Says which.
pub(crate) fn lend(name: &str) -> Result<String, String> {
    lend_after(name, |_| Ok(()))
}

pub(crate) fn lend_after(
    name: &str,
    save: impl FnOnce(&str) -> Result<(), String>,
) -> Result<String, String> {
    profile_store::preview(&profiles_dir(), name)?;
    let first = crate::bar::word(crate::native_text::current(), "prof.first");
    let before = stays(name, first)?;
    save(&before)?;
    switch_to(name, None)?;
    Ok(before)
}

/// It is put on by itself at those hours, and out of them the one that is
/// said for the rest, or `rest`.
pub(crate) fn give_hours(
    name: &str,
    hours: &crate::assistant::Hours,
    rest: &str,
) -> Result<(), String> {
    config::update(|cfg| {
        let rules = &mut cfg.profile_rules;
        rules.enabled = true;
        rules.schedule_profile = name.into();
        rules.schedule_from.clone_from(&hours.from);
        rules.schedule_to.clone_from(&hours.to);
        rules.schedule_days.clone_from(&hours.days);
        if (rules.other_profile.is_empty() || rules.other_profile == name) && rest != name {
            rules.other_profile = rest.into();
        }
        Ok(())
    })?;
    crate::bar::look_again();
    Ok(())
}

/// Make the named profile the active config; repositions windows and tells
/// every surface to re-read. Returns the applied config.
pub(crate) async fn profile_apply(
    name: String,
    expected: Option<Config>,
) -> Result<Config, String> {
    util::blocking(move || switch_to(&name, expected)).await?
}

/// About this PC and this person, and not about a way of working: a profile
/// saved before one of these was changed does not bring back what it was.
pub(crate) const PERSONS: [&str; 29] = [
    "alwaysGames",
    "neverGames",
    "rules",
    "aiHelp",
    "appNotices",
    "assistantAi",
    "assistantGlobal",
    "assistantModel",
    "assistantWeekly",
    "autostart",
    "backupFolder",
    "clipboardHistoryLimit",
    "clipboardImages",
    "clipboardPersist",
    "clipboardRetentionDays",
    "clipboardSensitiveGuard",
    "contextMenu",
    "ignoredAppSuggestions",
    "ignoredUpdates",
    "language",
    "lookForUpdates",
    "menus",
    "nativeMaterial",
    "parts",
    "pluginTerms",
    "mediaTools",
    "profileRules",
    "skippedUpdate",
    "usageRecommendationsEnabled",
];

/// A profile as it is put on, over the settings there are.
fn of_the_person(profile: &Config, live: &Config) -> Result<Config, String> {
    let json = |cfg: &Config| serde_json::to_value(cfg).map_err(|e| e.to_string());
    let (mut next, live) = (json(profile)?, json(live)?);
    for key in PERSONS {
        next[key] = live[key].clone();
    }
    // The looks that were kept are at hand in all of them.
    let looks = |all: &serde_json::Value| all["looks"].as_array().cloned().unwrap_or_default();
    let mut all = looks(&live);
    for look in looks(&next) {
        if !all.iter().any(|one| one["name"] == look["name"]) {
            all.push(look);
        }
    }
    next["looks"] = all.into();
    serde_json::from_value(next).map_err(|e| e.to_string())
}

pub(crate) fn switch_to(name: &str, expected: Option<Config>) -> Result<Config, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let live = config::load();
    // The profile in use already is what is on screen.
    if live.last_profile == name.trim() {
        return Ok(live);
    }
    let mut cfg = profile_store::preview(&profiles_dir(), name)?.config;
    if expected.is_some_and(|reviewed| {
        serde_json::to_value(reviewed).ok() != serde_json::to_value(&cfg).ok()
    }) {
        return Err("BOOKI_PROFILE_CHANGED".into());
    }
    // Leaving a profile keeps everything done in it. If that cannot be
    // written, switching would lose it: stay.
    profile_store::keep(&profiles_dir(), &live)?;
    cfg.last_profile = name.trim().to_string();
    cfg.auto_saved = false;
    apply_config_snapshot(of_the_person(&cfg, &live)?)
}
pub(crate) async fn profile_preview(name: String) -> Result<profile_store::Preview, String> {
    util::blocking(move || profile_preview_now(name)).await?
}

fn profile_preview_now(name: String) -> Result<profile_store::Preview, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::preview(&profiles_dir(), &name)
}
pub(crate) async fn profile_duplicate(name: String, new_name: String) -> Result<(), String> {
    util::blocking(move || profile_duplicate_now(name, new_name)).await?
}

fn profile_duplicate_now(name: String, new_name: String) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::copy(&profiles_dir(), &name, &new_name)
}
pub(crate) async fn profile_rename(name: String, new_name: String) -> Result<(), String> {
    util::blocking(move || profile_rename_now(name, new_name)).await?
}

fn profile_rename_now(name: String, new_name: String) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let root = profiles_dir();
    let (old, new) = (name.trim(), new_name.trim());
    if old != new && old.to_lowercase() == new.to_lowercase() {
        profile_store::rename_case(&root, old, new)?;
        let _ = follow_rename(old, new);
        crate::bar::look_again();
        return Ok(());
    }
    profile_store::copy(&root, &name, &new_name)?;
    if let Err(error) = follow_rename(old, new) {
        let _ = profile_store::delete(&root, new);
        return Err(error);
    }
    if let Err(error) = profile_store::delete(&root, &name) {
        let _ = follow_rename(new, old);
        // Keep both complete documents if rollback fails; never remove a
        // document that the live configuration may still reference.
        crate::bar::look_again();
        return Err(error);
    }
    crate::bar::look_again();
    Ok(())
}
pub(crate) async fn profile_deleted() -> Vec<profile_store::Deleted> {
    util::blocking(|| profile_store::deleted(&profiles_dir()))
        .await
        .unwrap_or_default()
}
pub(crate) async fn profile_restore(token: String) -> Result<String, String> {
    util::blocking(move || profile_restore_now(token)).await?
}

fn profile_restore_now(token: String) -> Result<String, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::restore(&profiles_dir(), &token)
}
pub(crate) async fn profile_delete(name: String) -> Result<String, String> {
    util::blocking(move || profile_delete_now(name)).await?
}

fn profile_delete_now(name: String) -> Result<String, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::delete(&profiles_dir(), &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_brings_its_dock_and_not_what_is_of_the_person() {
        let look = |name: &str| serde_json::json!({ "name": name, "look": {} });
        let live = Config {
            language: "es".into(),
            autostart: false,
            usage_recommendations_enabled: false,
            looks: vec![look("Sea"), look("Night")],
            icon_size: 40,
            ..Default::default()
        };
        let old = Config {
            language: "en".into(),
            autostart: true,
            usage_recommendations_enabled: true,
            looks: vec![look("Night"), look("Old")],
            icon_size: 60,
            ..Default::default()
        };
        let next = of_the_person(&old, &live).unwrap();
        assert_eq!((next.icon_size, next.language.as_str()), (60, "es"));
        assert!(!next.autostart && !next.usage_recommendations_enabled);
        let names = next.looks.iter().map(|one| one["name"].as_str().unwrap());
        assert_eq!(names.collect::<Vec<_>>(), ["Sea", "Night", "Old"]);
        // Each of them is a setting there is.
        let all = serde_json::to_value(&live).unwrap();
        assert!(PERSONS.iter().all(|key| all.get(key).is_some()));
    }

    #[test]
    fn a_dock_without_a_profile_gets_one_with_a_name_that_is_free() {
        let all = ["my dock".to_string(), "Work".to_string()];
        assert_eq!(called("My dock", &[], "Work").as_deref(), Some("My dock"));
        assert_eq!(called("My dock", &all, "").as_deref(), Some("My dock 2"));
        // Never that of the one that comes.
        let other = called("My dock", &all, "My dock 2");
        assert_eq!(other.as_deref(), Some("My dock 3"));
    }

    #[test]
    fn switching_rules_follow_a_renamed_profile() {
        let mut rules = config::ProfileRules {
            monitor_profile: "Work".into(),
            schedule_profile: "Work".into(),
            other_profile: "Home".into(),
            ..Default::default()
        };
        assert!(rename_in_rules(&mut rules, "Work", "Office"));
        assert_eq!(rules.monitor_profile, "Office");
        assert_eq!(rules.schedule_profile, "Office");
        assert_eq!(rules.other_profile, "Home");
        assert!(!rename_in_rules(&mut rules, "Gone", "Office"));
    }
}
