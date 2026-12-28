//! Clipboard history: the in-memory list, its encrypted on-disk copy and the
//! commands the clipboard widget calls.

use super::*;
use crate::clipboard_images::{self, ClipImage, Copied};
use std::collections::HashSet;

/// One clipboard-history entry (newest first), with all of its text; ids are monotonic so a list can tell its items apart.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(crate) struct ClipEntry {
    pub(crate) id: u64,
    pub(crate) text: String,
    pub(crate) ts: u64,
    #[serde(default)]
    pub(crate) favorite: bool,
    #[serde(default)]
    pub(crate) private: bool,
    /// A picture instead of a text (clipboard_images.rs has it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) image: Option<ClipImage>,
    /// What the person calls it, of what is kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) name: String,
}

pub(crate) const CLIP_HISTORY_MAX: usize = 60;

pub(crate) const CLIP_HISTORY_HARD_MAX: usize = 200;

/// Longer than this, a text is not kept: half of one would be pasted some day
/// as if it was whole.
pub(crate) const CLIP_TEXT_MAX: usize = 200_000;
/// All of them together, in bytes. The oldest go, favorites last.
const CLIP_TEXTS_MAX: usize = 8 * 1024 * 1024;
/// One can be written in up to this long.
pub(crate) const CLIP_EDIT_MAX: usize = 20_000;

pub(crate) const CLIP_DPAPI_MAGIC: &[u8] = b"booki-dpapi-v1\n";

pub(crate) static CLIP_STORAGE_FAILED: AtomicBool = AtomicBool::new(false);

pub(crate) const CLIP_JSON_MAGIC: &[u8] = b"booki-json-v1\n";

pub(crate) static CLIP_HISTORY: Mutex<Vec<ClipEntry>> = Mutex::new(Vec::new());

pub(crate) static CLIP_NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn clip_history_path() -> std::path::PathBuf {
    config::config_dir().join("clipboard-history.dat")
}

pub(crate) fn clip_legacy_history_path() -> std::path::PathBuf {
    config::config_dir().join("clipboard-history.json")
}

pub(crate) fn clip_limit(cfg: &Config) -> usize {
    (cfg.clipboard_history_limit as usize).clamp(1, CLIP_HISTORY_HARD_MAX)
}

pub(crate) fn clip_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Keep clipboard history bounded by the user's privacy and size policy.
pub(crate) fn clip_prune_locked(hist: &mut Vec<ClipEntry>, cfg: &Config) -> bool {
    let before = hist.len();
    if cfg.clipboard_retention_days > 0 {
        let days = cfg.clipboard_retention_days.min(365) as u64;
        let max_age = days.saturating_mul(24 * 60 * 60 * 1000);
        let cutoff = clip_now_ms().saturating_sub(max_age);
        hist.retain(|entry| entry.favorite || entry.ts >= cutoff);
    }
    // Pictures share one allowance, and texts another: the oldest go,
    // favorites last.
    let (mut pictures, mut texts) = (clipboard_images::MAX_TOTAL, CLIP_TEXTS_MAX);
    let mut over = HashSet::new();
    for favorite in [true, false] {
        for entry in hist.iter().filter(|e| e.favorite == favorite) {
            let (room, takes) = match &entry.image {
                Some(image) => (&mut pictures, image.bytes),
                None => (&mut texts, entry.text.len()),
            };
            match room.checked_sub(takes) {
                Some(left) => *room = left,
                None => {
                    over.insert(entry.id);
                }
            }
        }
    }
    hist.retain(|entry| !over.contains(&entry.id));
    let limit = clip_limit(cfg);
    if hist.len() > limit {
        // Favorites stay first in line for a slot, but the list keeps its
        // newest-first order: the oldest non-favorites are the ones dropped.
        let favorites = hist
            .iter()
            .filter(|entry| entry.favorite)
            .count()
            .min(limit);
        let mut favorite_slots = favorites;
        let mut other_slots = limit - favorites;
        hist.retain(|entry| {
            let slots = if entry.favorite {
                &mut favorite_slots
            } else {
                &mut other_slots
            };
            if *slots == 0 {
                return false;
            }
            *slots -= 1;
            true
        });
    }
    hist.len() != before
}

/// Serializes every write of the history file. The copy is taken while this
/// lock is held, so the last write always carries the newest list. With the
/// old clone-then-write order the watcher could clone, the user could clear
/// and save the empty list, and the watcher's older clone would then land last
/// and bring the history back on the next start.
static CLIP_PERSIST: Mutex<()> = Mutex::new(());

/// Bring back the kept history.
pub(crate) fn start() {
    clip_load_from_disk();
}

fn summary() -> ClipSummary {
    let hist = CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    ClipSummary {
        count: hist.len(),
        // Its card has a line for it.
        preview: hist.first().map(|e| e.text.chars().take(300).collect()),
        image: hist
            .first()
            .and_then(|e| Some(e.image.as_ref()?.id.clone())),
    }
}

/// Persist the current history. Callers must NOT hold the CLIP_HISTORY guard.
/// The history lock is held only for the copy, so a slow disk never stalls
/// readers of the list (save_config takes it on the UI thread).
pub(crate) fn clip_persist(cfg: &Config) {
    let _write = CLIP_PERSIST.lock().unwrap_or_else(|e| e.into_inner());
    crate::bar::hear(crate::bar::News::Copied(summary()));
    let snapshot = CLIP_HISTORY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    clip_write_disk(&snapshot, cfg);
    let names = |keep: &dyn Fn(&ClipEntry) -> bool| -> HashSet<String> {
        snapshot
            .iter()
            .filter(|entry| keep(entry))
            .filter_map(|entry| Some(entry.image.as_ref()?.id.clone()))
            .collect()
    };
    clipboard_images::settle(
        &names(&|_| true),
        &names(&|entry| cfg.clipboard_persist && !entry.private),
    );
}

fn clear_saved_history() {
    let path = clip_history_path();
    let mut failed = false;
    for file in [
        path.with_extension("unreadable.dat"),
        path,
        clip_legacy_history_path(),
    ] {
        failed |= snapshot::remove(&file).is_err();
    }
    CLIP_STORAGE_FAILED.store(failed, Ordering::Relaxed);
    if failed {
        log::warn!("Clipboard cleanup incomplete");
    }
}

/// Encrypt (DPAPI) and write one copy of the history. Only `clip_persist`
/// calls this, with the persist lock held.
fn clip_write_disk(hist: &[ClipEntry], cfg: &Config) {
    let path = clip_history_path();
    if !cfg.clipboard_persist {
        clear_saved_history();
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let persistable: Vec<&ClipEntry> = hist.iter().filter(|entry| !entry.private).collect();
    // Nothing left to keep (cleared or last item deleted): remove the file,
    // so a failed encryption can never bring deleted items back.
    if persistable.is_empty() {
        clear_saved_history();
        return;
    }
    if let Ok(text) = serde_json::to_vec(&persistable) {
        let result = clipboard_storage::payload(&text, win::protect_data(&text), cfg!(windows))
            .map_err(str::to_string)
            .and_then(|payload| snapshot::write_bytes(&path, &payload));
        CLIP_STORAGE_FAILED.store(result.is_err(), Ordering::Relaxed);
        match result {
            Ok(()) => {
                if snapshot::remove(&clip_legacy_history_path()).is_err() {
                    CLIP_STORAGE_FAILED.store(true, Ordering::Relaxed);
                }
            }
            Err(error) => log::warn!("Clipboard history could not be saved: {error}"),
        }
    }
}

pub(crate) fn clip_parse_disk(bytes: &[u8]) -> Option<Vec<ClipEntry>> {
    if let Some(body) = bytes.strip_prefix(CLIP_DPAPI_MAGIC) {
        let plain = win::unprotect_data(body)?;
        return serde_json::from_slice::<Vec<ClipEntry>>(&plain).ok();
    }
    if let Some(body) = bytes.strip_prefix(CLIP_JSON_MAGIC) {
        return serde_json::from_slice::<Vec<ClipEntry>>(body).ok();
    }
    serde_json::from_slice::<Vec<ClipEntry>>(bytes).ok()
}

pub(crate) fn clip_apply_config(cfg: &Config) {
    clip_prune_locked(
        &mut CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner()),
        cfg,
    );
    clip_persist(cfg);
}

pub(crate) fn clip_load_from_disk() {
    let cfg = config::load();
    if !cfg.clipboard_persist {
        clear_saved_history();
        clipboard_images::settle(&HashSet::new(), &HashSet::new());
        return;
    }
    // A file that exists but can't be read now (DPAPI hiccup, mid-write) must
    // not be overwritten: it is set aside below.
    let kept = fs::read(clip_history_path()).ok();
    let parsed = kept.as_deref().and_then(clip_parse_disk);
    let unreadable = kept.is_some() && parsed.is_none();
    let protected = kept
        .as_deref()
        .is_none_or(|bytes| bytes.starts_with(CLIP_DPAPI_MAGIC));
    let (mut hist, loaded_legacy) = parsed
        .map(|hist| (hist, false))
        .or_else(|| {
            fs::read(clip_legacy_history_path())
                .ok()
                .and_then(|bytes| clip_parse_disk(&bytes).map(|hist| (hist, true)))
        })
        .unwrap_or_default();
    let pruned = clip_prune_locked(&mut hist, &cfg);
    let next_id = hist
        .iter()
        .map(|entry| entry.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    CLIP_NEXT_ID.store(next_id.max(1), Ordering::Relaxed);
    *CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner()) = hist;
    if unreadable {
        // The next copy writes this file again: keep the old one beside it.
        let _ = fs::rename(
            clip_history_path(),
            clip_history_path().with_extension("unreadable.dat"),
        );
    } else if loaded_legacy || pruned || !protected {
        // Otherwise the file already says this: no write at every start.
        clip_persist(&cfg);
    }
}

pub(crate) fn clip_enforce_current_policy() {
    let cfg = config::load();
    let changed = clip_prune_locked(
        &mut CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner()),
        &cfg,
    );
    if changed {
        clip_persist(&cfg);
    }
}

pub(crate) fn clip_looks_sensitive(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 8 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("-----begin ") && lower.contains(" private key-----") {
        return true;
    }
    if lower.starts_with("bearer ") && trimmed.len() > 20 {
        return true;
    }
    if lower.matches('.').count() == 2 && lower.starts_with("eyj") && trimmed.len() > 80 {
        return true;
    }
    for prefix in [
        "sk-",
        "oc_sk_",
        "ghp_",
        "gho_",
        "github_pat_",
        "xoxb-",
        "xoxp-",
        "akia",
    ] {
        if lower.starts_with(prefix) && trimmed.len() >= 20 {
            return true;
        }
    }
    let has_secret_label = [
        "password",
        "passwd",
        "pwd",
        "contraseña",
        "contrasena",
        "api_key",
        "apikey",
        "access_key",
        "client_secret",
        "private_key",
        "secret",
        "token",
    ]
    .iter()
    .any(|label| lower.contains(label));
    has_secret_label && (lower.contains('=') || lower.contains(':'))
}

/// Add or move to front a piece of clipboard text.
pub(crate) fn clip_remember(text: &str) {
    let cfg = config::load();
    if text.trim().is_empty() || text.chars().count() > CLIP_TEXT_MAX {
        return;
    }
    // A key of the Assistant never stays, whatever was chosen for the others.
    let key = text.contains("oc_sk_") && crate::assistant::tells_a_secret(text);
    if key || cfg.clipboard_sensitive_guard && crate::assistant::tells_a_secret(text) {
        return;
    }
    clip_push(&cfg, text.to_string(), None);
}

/// Add or move to front a copied picture.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn clip_remember_image(copied: &Copied) {
    let cfg = config::load();
    if !cfg.clipboard_images {
        return;
    }
    if let Some(image) = clipboard_images::remember(copied) {
        clip_push(&cfg, String::new(), Some(image));
    }
}

/// A secret copied only to hand it over leaves no trace in the history.
pub(crate) fn clip_forget(secret: &str) {
    let forgotten = {
        let mut hist = CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner());
        let before = hist.len();
        hist.retain(|entry| !entry.text.contains(secret));
        hist.len() != before
    };
    if forgotten {
        clip_persist(&config::load());
    }
}

fn clip_push(cfg: &Config, text: String, image: Option<ClipImage>) {
    let same = |entry: &ClipEntry| entry.text == text && entry.image == image;
    let should_write = {
        let mut hist = CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner());
        let pruned = clip_prune_locked(&mut hist, cfg);
        if hist.first().is_some_and(same) {
            // Already the most recent entry — nothing changed.
            pruned || !cfg.clipboard_persist
        } else {
            let had = hist.iter().find(|entry| same(entry));
            let (favorite, private, name) = had
                .map(|entry| (entry.favorite, entry.private, entry.name.clone()))
                .unwrap_or_default();
            hist.retain(|e| !same(e)); // de-dupe: re-copying an older entry moves it up
            hist.insert(
                0,
                ClipEntry {
                    id: CLIP_NEXT_ID.fetch_add(1, Ordering::Relaxed),
                    text,
                    ts: clip_now_ms(),
                    favorite,
                    private,
                    image,
                    name,
                },
            );
            clip_prune_locked(&mut hist, cfg);
            true
        }
    };
    if should_write {
        clip_persist(cfg);
    }
}

/// Clipboard sequence number of the last copy that was recorded.
#[cfg(windows)]
static CLIP_SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Record the clipboard if it changed since the last look. The announcement
/// and the recovery sampler both come through here, so an item the user
/// deleted is not picked up again by whichever of the two looks later. False
/// when there was nothing to read, which can also mean another program is
/// holding the clipboard open right now.
#[cfg(windows)]
pub(crate) fn clip_sample() -> bool {
    let sequence = win::clipboard_sequence();
    if sequence != 0 && CLIP_SEEN.load(Ordering::Relaxed) == sequence {
        return true;
    }
    // A table or a formatted text also carries a picture of itself: the text wins.
    if let Some(text) = win::clipboard_get_text() {
        CLIP_SEEN.store(sequence, Ordering::Relaxed);
        clip_remember(&text);
        return true;
    }
    let Some(copied) = win::clipboard_get_image() else {
        return false;
    };
    CLIP_SEEN.store(sequence, Ordering::Relaxed);
    clip_remember_image(&copied);
    true
}

/// Is anything actually consuming clipboard history right now? Only the
/// Windows-only watcher thread asks, so the whole helper is cfg'd with it.
#[cfg(windows)]
pub(crate) fn clipboard_feature_active(cfg: &config::Config) -> bool {
    cfg.clipboard_persist || config::has_widget(&cfg.pinned, "clipboard", &|_| true)
}
pub(crate) fn clipboard_storage_failed() -> bool {
    CLIP_STORAGE_FAILED.load(Ordering::Relaxed)
}

// Every command below can encrypt and fsync the history file, and that write
// waits for any write already in progress, so they all run on the blocking
// pool instead of the UI thread.

/// Clipboard history for the widget flyout (newest first).
pub(crate) async fn clipboard_history(limit: Option<usize>) -> Vec<ClipEntry> {
    util::blocking(move || {
        clip_enforce_current_policy();
        let cfg = config::load();
        let cap = limit.unwrap_or(CLIP_HISTORY_MAX).min(clip_limit(&cfg));
        let hist = CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner());
        hist.iter().take(cap).cloned().collect()
    })
    .await
    .unwrap_or_default()
}

#[derive(serde::Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct ClipSummary {
    pub(crate) count: usize,
    pub(crate) preview: Option<String>,
    /// The newest one is a picture: its id.
    pub(crate) image: Option<String>,
}

/// Count + the newest entry's text in ONE round trip — the bar widget shows a
/// live preview of what you last copied, not just a bare number.
pub(crate) async fn clipboard_summary() -> ClipSummary {
    util::blocking(|| {
        clip_enforce_current_policy();
        summary()
    })
    .await
    .unwrap_or_default()
}

/// Put a history entry (or freshly-edited text) back on the OS clipboard, and
/// record/bump it in history immediately — instant UI feedback instead of
/// waiting for the background watcher's next tick.
pub(crate) async fn clipboard_copy(text: String) -> bool {
    util::blocking(move || {
        let ok = win::set_clipboard_text(&text);
        if ok {
            clip_remember(&text);
        }
        ok
    })
    .await
    .unwrap_or(false)
}

/// Put a picture of the history back on the clipboard.
pub(crate) async fn clipboard_copy_image(id: String) -> bool {
    util::blocking(move || {
        let Some(png) = clipboard_images::bytes(&id) else {
            return false;
        };
        let ok = win::set_clipboard_image(&png);
        if ok {
            clip_remember_image(&Copied::Png(png.to_vec()));
        }
        ok
    })
    .await
    .unwrap_or(false)
}

/// Change the in-memory list, then persist it, off the UI thread.
async fn clip_edit(edit: impl FnOnce(&mut Vec<ClipEntry>, &Config) + Send + 'static) {
    let _ = util::blocking(move || {
        let cfg = config::load();
        edit(
            &mut CLIP_HISTORY.lock().unwrap_or_else(|e| e.into_inner()),
            &cfg,
        );
        clip_persist(&cfg);
    })
    .await;
}
pub(crate) async fn clipboard_delete(id: u64) {
    clip_edit(move |hist, _| hist.retain(|e| e.id != id)).await;
}
pub(crate) async fn clipboard_favorite(id: u64, favorite: bool) {
    clip_edit(move |hist, cfg| {
        if let Some(entry) = hist.iter_mut().find(|entry| entry.id == id) {
            entry.favorite = favorite;
        }
        clip_prune_locked(hist, cfg);
    })
    .await;
}
/// What is called something is kept.
pub(crate) async fn clipboard_name(id: u64, name: String) {
    clip_edit(move |hist, cfg| {
        if let Some(entry) = hist.iter_mut().find(|entry| entry.id == id) {
            entry.name = name.trim().chars().take(60).collect();
            entry.favorite |= !entry.name.is_empty();
        }
        clip_prune_locked(hist, cfg);
    })
    .await;
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn can_share(id: u64, text: &str) -> bool {
    CLIP_HISTORY.lock().is_ok_and(|entries| {
        entries.iter().any(|entry| {
            entry.id == id && !entry.private && entry.image.is_none() && entry.text == text
        })
    })
}
pub(crate) async fn clipboard_private(id: u64, private: bool) {
    clip_edit(move |hist, _| {
        if let Some(entry) = hist.iter_mut().find(|entry| entry.id == id) {
            entry.private = private;
        }
    })
    .await;
}
pub(crate) async fn clipboard_clear() {
    clip_edit(|hist, _| hist.clear()).await;
}

#[cfg(test)]
mod prune_tests {
    use super::*;

    fn entry(id: u64, favorite: bool) -> ClipEntry {
        ClipEntry {
            id,
            text: id.to_string(),
            ts: clip_now_ms(),
            favorite,
            private: false,
            image: None,
            name: String::new(),
        }
    }

    #[test]
    fn a_key_is_recognised_and_ordinary_text_is_not() {
        assert!(clip_looks_sensitive(&format!(
            "{}\npassword: demo",
            "a ".repeat(1200)
        )));
        for secret in [
            "oc_sk_an_example_of_a_key",
            "sk-1234567890abcdefghij",
            "password: hunter22",
        ] {
            assert!(clip_looks_sensitive(secret), "{secret}");
        }
        for text in [
            "https://opencode.ai/docs/go/",
            "oc_sk_",
            "Call Ana about the tokens",
        ] {
            assert!(!clip_looks_sensitive(text), "{text}");
        }
    }

    #[test]
    fn pictures_share_one_allowance_and_the_oldest_leave_first() {
        let cfg = Config {
            clipboard_retention_days: 0,
            ..Config::default()
        };
        let picture = |id: u64, favorite: bool| ClipEntry {
            image: Some(ClipImage {
                id: id.to_string(),
                width: 1,
                height: 1,
                bytes: clipboard_images::MAX_TOTAL / 2,
            }),
            name: String::new(),
            ..entry(id, favorite)
        };
        let mut hist = vec![
            entry(5, false),
            picture(4, false),
            picture(3, false),
            picture(2, true),
        ];
        assert!(clip_prune_locked(&mut hist, &cfg));
        let ids: Vec<u64> = hist.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![5, 4, 2]);
    }

    #[test]
    fn long_texts_are_whole_and_share_an_allowance_of_their_own() {
        let cfg = Config {
            clipboard_retention_days: 0,
            ..Config::default()
        };
        let long = |id: u64, favorite: bool| ClipEntry {
            text: "x".repeat(CLIP_TEXTS_MAX / 2 - 10),
            ..entry(id, favorite)
        };
        let mut hist = vec![
            entry(5, false),
            long(4, false),
            long(3, false),
            long(2, true),
        ];
        assert!(clip_prune_locked(&mut hist, &cfg));
        let ids: Vec<u64> = hist.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![5, 4, 2], "a favorite stays");
        assert_eq!(hist[1].text.len(), CLIP_TEXTS_MAX / 2 - 10);
    }

    #[test]
    fn pruning_keeps_newest_first_and_drops_the_oldest_non_favorites() {
        let cfg = Config {
            clipboard_history_limit: 3,
            clipboard_retention_days: 0,
            ..Config::default()
        };
        // Newest first; the favorite (3) is older than the newest copies.
        let mut hist = vec![
            entry(5, false),
            entry(4, false),
            entry(3, true),
            entry(2, false),
            entry(1, false),
        ];
        assert!(clip_prune_locked(&mut hist, &cfg));
        let ids: Vec<u64> = hist.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![5, 4, 3]);
    }
}
