//! The settings file: reading, saving and telling who follows it.
use super::*;

pub(super) static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// In-memory copy of what is on disk.
///
/// `load()` used to read and parse `config.json` on every single call, and it is
/// called from 39 places — including watcher loops that tick every 80ms and
/// 300ms, and four times per `set_dock_frame` (which the dock issues on every
/// reframe). With an auto-hide taskbar that worked out to roughly twelve full
/// read+parse cycles per second, forever.
///
/// This is safe to cache because `save()` below is the only writer of
/// `config.json`: import and profile-apply write elsewhere and then call it, so
/// there is exactly one place to keep in sync. The trade-off is that editing
/// `config.json` by hand while Booki is running no longer takes effect until
/// restart — it never really did, since the app rewrites the file constantly.
pub(super) static CACHE: RwLock<Option<Arc<Config>>> = RwLock::new(None);

/// Directory where Booki stores its data.
pub fn config_dir() -> PathBuf {
    // Windows resolves this through Known Folders, not APPDATA. Keep the
    // subprocess regression isolated on every platform; production builds
    // do not include this override.
    #[cfg(test)]
    if let Some(dir) = std::env::var_os("BOOKI_TEST_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push(env!("BOOKI_DATA"));
    dir
}

pub(super) fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub(super) fn backup_path() -> PathBuf {
    config_dir().join("config.bak.json")
}

/// Parse a config file if it exists and is valid JSON.
pub(super) fn read_config(path: &std::path::Path) -> Option<Config> {
    serde_json::from_slice(&crate::sealed::read(path)?).ok()
}

/// What a version before 2.2.3 left open is sealed, with nobody writing it.
pub(crate) fn seal() {
    let Ok(_guard) = WRITE_LOCK.lock() else {
        return;
    };
    for path in [config_path(), backup_path()] {
        crate::sealed::seal(&path);
    }
}

/// Load config from disk. Self-healing: if the main file is corrupt, recover from
/// the last-good backup (kept by `save`) instead of silently wiping the user's
/// pins, and stash the bad file for inspection. Falls back to defaults only when
/// neither file is usable (e.g. a genuine first run).
pub fn load() -> Config {
    // Fast path: hand back the cached copy. The read guard is dropped before
    // anything else runs — load_from_disk() applies migrations, which call
    // save(), which takes the write lock. Holding a guard across that would
    // deadlock.
    if let Some(cfg) = CACHE.read().ok().and_then(|g| g.clone()) {
        return (*cfg).clone();
    }
    let Ok(_guard) = WRITE_LOCK.lock() else {
        return Config::default();
    };
    load_locked()
}

/// Pollers keep one immutable revision. A save swaps the Arc only after
/// the disk write succeeds. Do not hold the read guard across load().
pub(crate) fn snapshot() -> Arc<Config> {
    let cached = CACHE.read().ok().and_then(|cfg| cfg.clone());
    cached.unwrap_or_else(|| Arc::new(load()))
}

pub(super) fn load_locked() -> Config {
    if let Some(cfg) = CACHE.read().ok().and_then(|g| g.clone()) {
        return (*cfg).clone();
    }
    let cfg = load_from_disk();
    if let Ok(mut w) = CACHE.write() {
        *w = Some(Arc::new(cfg.clone()));
    }
    cfg
}

/// Invalidate the cache so the next `load()` re-reads the file. For paths that
/// replace `config.json` behind `save()`'s back (import, restore).
pub fn invalidate_cache() {
    if let Ok(mut w) = CACHE.write() {
        *w = None;
    }
}

pub(super) static RECOVERY: Mutex<Option<crate::recovery::RecoveryReport>> = Mutex::new(None);

pub fn recovery_status() -> crate::recovery::RecoveryReport {
    RECOVERY
        .lock()
        .ok()
        .and_then(|value| value.clone())
        .unwrap_or_default()
}

pub fn acknowledge_recovery() {
    if let Ok(mut value) = RECOVERY.lock() {
        *value = None;
    }
}

/// An explicitly reviewed import may replace damaged data; retain the block on failure.
pub fn save_replacement(cfg: &Config) -> Result<(), String> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| "config lock failed".to_string())?;
    let previous = recovery_status();
    acknowledge_recovery();
    let result = save_locked(cfg);
    if result.is_err() {
        if let Ok(mut status) = RECOVERY.lock() {
            *status = Some(previous);
        }
    }
    result
}

pub(super) fn load_from_disk() -> Config {
    let path = config_path();
    // Sweep leftover temp files from an interrupted atomic save. The name
    // carries a pid (see save), so a crashed run leaves one behind.
    if let Ok(entries) = fs::read_dir(config_dir()) {
        for e in entries.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("config.json.") && name.ends_with(".tmp") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    let (mut cfg, report) = crate::recovery::read::<Config>(&path, &backup_path());
    let blocked = report.blocked;
    if let Ok(mut status) = RECOVERY.lock() {
        *status = Some(report);
    }
    // Do not let migrations overwrite evidence when neither copy can be read.
    if blocked {
        return cfg;
    }
    if migrate(&mut cfg) {
        let _ = save_locked(&cfg);
    }
    // Named groups are durable containers, including empty and single-item
    // groups. Loading a profile or changing a preference never ungroups them.
    // Existing setups that lost the onboarded flag should skip tips only when
    // they already have pins — never key off seen_version alone (changelog
    // stamps that on first boot and would skip onboarding).
    if !cfg.onboarded && !cfg.pinned.is_empty() {
        cfg.onboarded = true;
        cfg.settings_intro_seen = true;
        let _ = save_locked(&cfg);
    }
    cfg.revision = read_config(&path).map_or(cfg.revision, |saved| saved.revision);
    cfg
}

/// Persist config to disk, creating the directory if needed.
///
/// Writes to a temp file then renames, so a crash mid-write can never leave a
/// truncated/corrupt config that would wipe the user's pinned apps.
/// Services that act on settings (backup, focus timers, automatic profiles)
/// wait here instead of re-reading the config on a timer. The message is only
/// "something changed": a receiver reads `snapshot()` for what is true now.
pub(super) static CHANGE_LISTENERS: Mutex<Vec<std::sync::mpsc::Sender<()>>> =
    Mutex::new(Vec::new());

pub fn changes() -> std::sync::mpsc::Receiver<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    CHANGE_LISTENERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(tx);
    rx
}

/// Also called when something the services look at besides the settings
/// changed: a monitor came or went.
pub fn announce_change() {
    CHANGE_LISTENERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|listener| listener.send(()).is_ok());
}

pub fn save(config: &Config) -> Result<(), String> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| "config lock failed".to_string())?;
    save_locked(config)
}

/// Merge only edited top-level keys while holding the same lock as all writes.
pub fn patch(patch: serde_json::Value) -> Result<Config, String> {
    patch_checked(patch, None, None)
}

pub fn patch_checked(
    patch: serde_json::Value,
    base: Option<&serde_json::Value>,
    expected: Option<u64>,
) -> Result<Config, String> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| "config lock failed".to_string())?;
    let current = serde_json::to_value(load_locked()).map_err(|e| e.to_string())?;
    let merged = crate::config_transaction::merge(current, &patch, base, expected)?;
    let updated: Config = serde_json::from_value(merged).map_err(|e| e.to_string())?;
    save_locked(&updated)?;
    Ok(load_locked())
}

/// Apply a native mutation to the latest config in the same write transaction.
pub fn update(edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<Config, String> {
    let _guard = WRITE_LOCK
        .lock()
        .map_err(|_| "config lock failed".to_string())?;
    let mut current = load_locked();
    edit(&mut current)?;
    save_locked(&current)?;
    Ok(load_locked())
}

pub(super) fn save_locked(config: &Config) -> Result<(), String> {
    if recovery_status().blocked {
        return Err("BOOKI_RECOVERY_REQUIRED".into());
    }

    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Preserve named group containers. Only an explicit Ungroup or
    // Remove operation changes their identity.
    //
    // Preserve one-way progress flags: Settings often holds a stale snapshot and
    // used to rewrite onboarded/seenVersion back to false/"" on every slider save.
    let mut to_write = config.clone();
    // Only canonical values reach disk, whatever an older version wrote.
    if !matches!(to_write.notch_mode.trim(), "floating" | "smart") {
        to_write.notch_mode = "attached".into();
    }
    canonical_look(&mut to_write);
    // The cache mirrors what is on disk, so it answers this without a read.
    let existing = CACHE
        .read()
        .ok()
        .and_then(|g| g.clone())
        .or_else(|| read_config(&config_path()).map(Arc::new));
    to_write.revision = existing
        .as_ref()
        .map_or(1, |saved| saved.revision.saturating_add(1));
    if let Some(existing) = existing {
        if existing.onboarded {
            to_write.onboarded = true;
        }
        if existing.settings_intro_seen {
            to_write.settings_intro_seen = true;
        }
        if to_write.seen_version.is_empty() && !existing.seen_version.is_empty() {
            to_write.seen_version.clone_from(&existing.seen_version);
        }
    }
    let text = serde_json::to_vec(&to_write).map_err(|e| e.to_string())?;
    let shut = crate::sealed::shut(&text);
    let final_path = config_path();
    // WRITE_LOCK serializes the complete read/modify/write transaction in this
    // process. The pid also isolates its temporary file from another process.
    let tmp_path = dir.join(format!("config.json.{}.tmp", std::process::id()));
    // Write the temp file and flush it all the way to disk before renaming, so a
    // power loss right after the rename can't leave an empty/zero-length config.
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        f.write_all(&shut).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    crate::snapshot::replace(&tmp_path, &final_path).map_err(|e| e.to_string())?;
    // Cache what was actually persisted, not the caller's value: the two differ
    // (notch_mode is normalized, multi_notch_enabled forced off, and the
    // one-way progress flags above are restored from disk). Caching the input
    // would let the cache drift from the file.
    if let Ok(mut w) = CACHE.write() {
        *w = Some(Arc::new(to_write));
    }
    // Keep a redundant last-good copy so a later corruption of config.json can be
    // healed on the next load without losing the user's setup. Best-effort.
    if let Err(error) = crate::snapshot::write_bytes(&backup_path(), &shut) {
        log::warn!("Configuration saved; recovery snapshot could not be refreshed: {error}");
    }
    announce_change();
    Ok(())
}

/// Take a consistent snapshot under the same lock used by settings writes.
pub fn backup_for_update() -> Result<(), String> {
    let _guard = WRITE_LOCK.lock().map_err(|e| e.to_string())?;
    crate::update_backup::snapshot(&config_dir()).map(|_| ())
}
