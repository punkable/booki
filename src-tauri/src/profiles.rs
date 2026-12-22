//! Dock profiles: full config snapshots the user can switch between with one
//! click (e.g. "Trabajo" / "Gaming"). Stored as %APPDATA%\Booki\profiles\{name}.json.

use super::*;

pub(crate) fn profiles_dir() -> std::path::PathBuf {
    config::config_dir().join("profiles")
}

/// Sanitized file path for a profile name (no separators/dots → no traversal).
pub(crate) fn profile_file(name: &str) -> Result<std::path::PathBuf, String> {
    profile_store::path(&profiles_dir(), name)
}

#[tauri::command]
pub(crate) fn profile_list() -> Vec<String> {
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
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// Point the switching rules at a renamed profile; without this automatic
/// switching looks for the old name and silently stops.
fn rename_in_rules(rules: &mut config::ProfileRules, old: &str, new: &str) -> bool {
    let mut changed = false;
    for name in [
        &mut rules.monitor_profile,
        &mut rules.schedule_profile,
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
#[tauri::command]
pub(crate) fn profile_save(
    app: AppHandle,
    name: String,
    overwrite: Option<bool>,
) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let path = profile_file(&name)?;
    if (path.exists() || path.with_extension("bak").exists()) && overwrite != Some(true) {
        return Err("BOOKI_PROFILE_EXISTS".into());
    }
    std::fs::create_dir_all(profiles_dir()).map_err(|e| e.to_string())?;
    let mut cfg = config::load();
    cfg.last_profile = name.trim().to_string();
    let text = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    let backup = path.with_extension("bak");
    let previous = config_document::read(&path)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok());
    // A corrupt snapshot must never replace a valid recovery copy.
    if let Some(previous) = previous {
        snapshot::write(&backup, &previous)?;
    } else if !backup.exists() {
        snapshot::write(&backup, &text)?;
    }
    snapshot::write(&path, &text)?;
    config::patch(serde_json::json!({ "lastProfile": cfg.last_profile }))?;
    let _ = app.emit("booki://config-changed", ());
    Ok(())
}

/// Make the named profile the active config; repositions windows and tells
/// every surface to re-read. Returns the applied config.
#[tauri::command]
pub(crate) fn profile_apply(
    app: AppHandle,
    name: String,
    expected: Option<Config>,
) -> Result<Config, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let mut cfg = profile_store::preview(&profiles_dir(), &name)?.config;
    if expected.is_some_and(|reviewed| {
        serde_json::to_value(reviewed).ok() != serde_json::to_value(&cfg).ok()
    }) {
        return Err("BOOKI_PROFILE_CHANGED".into());
    }
    cfg.last_profile = name.trim().to_string();
    // The switching rules are global: a profile saved before they changed
    // must not bring back its old copy of them.
    let live = config::load();
    // Notes and tasks are written every day; a profile is saved now and then.
    // Put what was written since back into the profile being left.
    if live.last_profile != cfg.last_profile {
        if let Err(error) = profile_store::keep_writing(&profiles_dir(), &live) {
            log::warn!("Notes could not be kept in {}: {error}", live.last_profile);
        }
    }
    cfg.profile_rules = live.profile_rules;
    cfg.backup_folder = live.backup_folder;
    // About this PC and this person, not about a way of working.
    cfg.plugin_terms = live.plugin_terms;
    cfg.ignored_updates = live.ignored_updates;
    cfg.clipboard_persist = live.clipboard_persist;
    cfg.clipboard_retention_days = live.clipboard_retention_days;
    cfg.clipboard_history_limit = live.clipboard_history_limit;
    cfg.clipboard_sensitive_guard = live.clipboard_sensitive_guard;
    apply_config_snapshot(&app, cfg)
}

#[tauri::command]
pub(crate) fn profile_preview(name: String) -> Result<profile_store::Preview, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::preview(&profiles_dir(), &name)
}

#[tauri::command]
pub(crate) fn profile_duplicate(name: String, new_name: String) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::copy(&profiles_dir(), &name, &new_name)
}

#[tauri::command]
pub(crate) fn profile_rename(app: AppHandle, name: String, new_name: String) -> Result<(), String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    let root = profiles_dir();
    let (old, new) = (name.trim(), new_name.trim());
    if old != new && old.to_lowercase() == new.to_lowercase() {
        profile_store::rename_case(&root, old, new)?;
        let _ = follow_rename(old, new);
        let _ = app.emit("booki://config-changed", ());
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
        let _ = app.emit("booki://config-changed", ());
        return Err(error);
    }
    let _ = app.emit("booki://config-changed", ());
    Ok(())
}

#[tauri::command]
pub(crate) fn profile_deleted() -> Vec<profile_store::Deleted> {
    profile_store::deleted(&profiles_dir())
}

#[tauri::command]
pub(crate) fn profile_restore(token: String) -> Result<String, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::restore(&profiles_dir(), &token)
}

#[tauri::command]
pub(crate) fn profile_delete(name: String) -> Result<String, String> {
    let _guard = profile_store::LOCK.lock().map_err(|e| e.to_string())?;
    profile_store::delete(&profiles_dir(), &name)
}

#[cfg(test)]
mod tests {
    use super::*;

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
