//! The settings file: reading, saving and telling who follows it.
use super::*;

/// Who changes the settings. Held only for what is done in memory, so whoever
/// draws never waits here for a disk.
pub(super) static WRITE_LOCK: Mutex<()> = Mutex::new(());
/// Who writes them on the disk, and the last revision that is there. Taken
/// after `WRITE_LOCK` or without it, never before.
static DISK: Mutex<u64> = Mutex::new(0);
/// Somebody is on the way to write what changed.
static LATER: AtomicBool = AtomicBool::new(false);
/// A burst of changes is written once.
const SOON: Duration = Duration::from_millis(120);

/// The settings as they are. What is on the disk follows them: at once for who
/// has to be sure (`update`, `save`, `patch`), and a moment later for who is
/// drawing (`update_soon`).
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
    let Ok(_disk) = DISK.lock() else {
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

/// Read them again from the disk.
#[cfg(test)]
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
    let previous = recovery_status();
    acknowledge_recovery();
    let result = save(cfg);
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
        let _ = put(&settled(&cfg));
    }
    // Named groups are durable containers, including empty and single-item
    // groups. Loading a profile or changing a preference never ungroups them.
    // Existing setups that lost the onboarded flag should skip tips only when
    // they already have pins — never key off seen_version alone (changelog
    // stamps that on first boot and would skip onboarding).
    if !cfg.onboarded && !cfg.pinned.is_empty() {
        cfg.onboarded = true;
        cfg.settings_intro_seen = true;
        let _ = put(&settled(&cfg));
    }
    cfg.revision = read_config(&path).map_or(cfg.revision, |saved| saved.revision);
    *DISK.lock().unwrap_or_else(|e| e.into_inner()) = cfg.revision;
    cfg
}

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
    change(|current| {
        *current = config.clone();
        Ok(())
    })
    .map(drop)
}

/// These settings, by their names, with the rest as they are.
pub(super) fn put_on(current: &mut Config, patch: &serde_json::Value) -> Result<(), String> {
    let mut all = serde_json::to_value(&*current).map_err(|e| e.to_string())?;
    for (key, value) in patch.as_object().ok_or("invalid config patch")? {
        if key == "revision" || all.get(key).is_none() {
            return Err(format!("unknown or protected config field: {key}"));
        }
        all[key] = value.clone();
    }
    *current = serde_json::from_value(all).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn patch(patch: serde_json::Value) -> Result<Config, String> {
    update(|current| put_on(current, &patch))
}

/// The same from the thread that draws (`update_soon`).
pub fn patch_soon(patch: serde_json::Value) -> Result<(), String> {
    update_soon(|current| put_on(current, &patch))
}

/// Change the latest settings, and be sure that it is on the disk. It waits for
/// it: not for the thread that draws.
pub fn update(edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<Config, String> {
    change(edit).map(|now| (*now).clone())
}

/// Change them now, and have them written in a moment by somebody else. Only
/// an edit that says no, or settings that could not be read, are an error; a
/// disk that refuses is tried again, and the person is told.
pub fn update_soon(edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<(), String> {
    commit(edit)?;
    write_later();
    Ok(())
}

fn change(edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<Arc<Config>, String> {
    let (before, now) = commit(edit)?;
    if let Err(error) = flush() {
        // As if nothing had been done, unless something else was since then.
        let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut cache = CACHE.write().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_some_and(|there| Arc::ptr_eq(there, &now)) {
            *cache = Some(before);
            drop(cache);
            announce_change();
            return Err(error);
        }
        drop(cache);
        log::warn!("the settings are not on the disk yet: {error}");
        write_later();
    }
    Ok(now)
}

/// The change in memory, that everybody sees from now on: what there was, and
/// what there is.
fn commit(
    edit: impl FnOnce(&mut Config) -> Result<(), String>,
) -> Result<(Arc<Config>, Arc<Config>), String> {
    let now = {
        let _guard = WRITE_LOCK
            .lock()
            .map_err(|_| "config lock failed".to_string())?;
        let mut next = load_locked();
        if recovery_status().blocked {
            return Err("BOOKI_RECOVERY_REQUIRED".into());
        }
        let before = Arc::new(next.clone());
        edit(&mut next)?;
        let next = Arc::new(settled(&next));
        if let Ok(mut cache) = CACHE.write() {
            *cache = Some(next.clone());
        }
        (before, next)
    };
    announce_change();
    Ok(now)
}

/// As they are kept: only values there are, one more than the last revision,
/// and what only goes forward does not go back, whoever saves an older copy.
fn settled(config: &Config) -> Config {
    let mut next = config.clone();
    if !matches!(next.notch_mode.trim(), "floating" | "smart") {
        next.notch_mode = "attached".into();
    }
    canonical_look(&mut next);
    // The cache mirrors what is on disk, so it answers this without a read.
    let there = CACHE.read().ok().and_then(|cache| cache.clone());
    let there = there.or_else(|| read_config(&config_path()).map(Arc::new));
    next.revision = there.as_ref().map_or(0, |there| there.revision) + 1;
    if let Some(there) = there {
        next.onboarded |= there.onboarded;
        next.settings_intro_seen |= there.settings_intro_seen;
        if next.seen_version.is_empty() {
            next.seen_version.clone_from(&there.seen_version);
        }
    }
    next
}

/// Write what is new, if there is. Also when Booki ends.
pub(crate) fn flush() -> Result<(), String> {
    let mut there = DISK.lock().unwrap_or_else(|e| e.into_inner());
    let now = CACHE.read().ok().and_then(|cache| cache.clone());
    let Some(now) = now.filter(|now| now.revision > *there) else {
        return Ok(());
    };
    put(&now)?;
    *there = now.revision;
    Ok(())
}

fn write_later() {
    if LATER.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        let mut wait = SOON;
        loop {
            std::thread::sleep(wait);
            LATER.store(false, Ordering::Release);
            let Err(error) = flush() else { return };
            if wait == SOON {
                log::warn!("the settings could not be written, and are tried again: {error}");
                crate::bar::not_saved();
            }
            wait = (wait * 4).clamp(Duration::from_secs(2), Duration::from_secs(60));
            // Another one has it now.
            if LATER.swap(true, Ordering::AcqRel) {
                return;
            }
        }
    });
}

/// On the disk: into a file beside it, all the way, and then in its place. A
/// power cut leaves the old one or the new one, never half of one.
fn put(config: &Config) -> Result<(), String> {
    let text = serde_json::to_vec(config).map_err(|e| e.to_string())?;
    let shut = crate::sealed::shut(&text)?;
    crate::snapshot::write_bytes(&config_path(), &shut)?;
    // Keep a redundant last-good copy so a later corruption of config.json can be
    // healed on the next load without losing the user's setup. Best-effort.
    if let Err(error) = crate::snapshot::write_bytes(&backup_path(), &shut) {
        log::warn!("Configuration saved; recovery snapshot could not be refreshed: {error}");
    }
    Ok(())
}

/// Take a consistent snapshot under the same lock used by settings writes.
/// `last`: one of the same update, made a while ago, that this one replaces.
pub fn backup_for_update(last: Option<&std::path::Path>) -> Result<std::path::PathBuf, String> {
    flush()?;
    let _disk = DISK.lock().map_err(|e| e.to_string())?;
    let new = crate::update_backup::snapshot(&config_dir())?;
    if let Some(last) = last.filter(|last| **last != new) {
        let _ = fs::remove_dir_all(last);
    }
    Ok(new)
}
