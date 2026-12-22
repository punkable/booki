//! Media session and system volume, for the Music and Volume widgets.

use super::*;

#[derive(serde::Serialize, Clone, PartialEq, Debug)]
pub(crate) struct MediaInfo {
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) playing: bool,
    /// The cover as a data URI; left out of the change event.
    pub(crate) thumb: Option<String>,
    /// Names the cover, so a window fetches each one once. Empty without one.
    pub(crate) art_id: String,
    pub(crate) position_ms: Option<u64>,
    pub(crate) duration_ms: Option<u64>,
    /// The player lets others move through the song.
    pub(crate) can_seek: bool,
    pub(crate) source: String,
}

/// Set while a media query runs, so a stalled media service holds one thread
/// instead of a new one per poll.
static MEDIA_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The same for play/pause/next/previous, so a button press never waits on
/// (or is dropped behind) a poll.
static CONTROL_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The last answer and when it arrived. The dock and the notch read from here;
/// only the readings thread asks Windows.
static LAST_MEDIA: Mutex<Option<(Option<MediaInfo>, std::time::Instant)>> = Mutex::new(None);

fn last_media() -> Option<Option<MediaInfo>> {
    let guard = LAST_MEDIA.lock().unwrap_or_else(|e| e.into_inner());
    let (media, at) = guard.as_ref()?;
    let mut media = media.clone();
    if let Some(m) = media.as_mut().filter(|m| m.playing) {
        // The song went on since it was read.
        let end = m.duration_ms.unwrap_or(u64::MAX);
        m.position_ms = m
            .position_ms
            .map(|p| (p + at.elapsed().as_millis() as u64).min(end));
    }
    Some(media)
}

/// Ask Windows what is playing. Covers are big and rarely change, so one is
/// only loaded again when something was announced (`fresh_cover`) or the
/// track is another.
pub(crate) fn read(fresh_cover: bool) -> Option<MediaInfo> {
    let known = LAST_MEDIA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|(media, _)| media.clone())
        .filter(|m| m.thumb.is_some() && !fresh_cover);
    let answer = bounded(&MEDIA_BUSY, move || {
        let same = |title: &str, artist: &str| {
            known
                .as_ref()
                .is_some_and(|k| k.title == title && k.artist == artist)
        };
        let now = win::media_now_playing(&|title, artist| !same(title, artist)).map(|m| {
            let (thumb, art_id) = match (m.thumb, &known) {
                (None, Some(k)) if same(&m.title, &m.artist) => (k.thumb.clone(), k.art_id.clone()),
                (thumb, _) => {
                    let id = thumb.as_deref().map(art_id).unwrap_or_default();
                    (thumb, id)
                }
            };
            MediaInfo {
                title: m.title,
                artist: m.artist,
                playing: m.playing,
                thumb,
                art_id,
                position_ms: m.position_ms,
                duration_ms: m.duration_ms,
                can_seek: m.can_seek,
                source: m.source,
            }
        });
        Some(now)
    });
    // The media service did not answer in time: that is not "nothing plays".
    let Some(now) = answer else {
        return last_media().flatten();
    };
    *LAST_MEDIA.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((now.clone(), std::time::Instant::now()));
    now
}

fn art_id(data: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The cover named in a change event, if it is still the current one.
#[tauri::command]
pub(crate) fn media_art(id: String) -> Option<String> {
    last_media()
        .flatten()
        .filter(|m| m.art_id == id)
        .and_then(|m| m.thumb)
}

/// Run a media call on its own thread and give up after a few seconds. The
/// system media service can stall; without a limit every later poll queued
/// behind it and the widgets froze until Booki restarted.
fn bounded<T: Send + Default + 'static>(
    busy: &'static std::sync::atomic::AtomicBool,
    f: impl FnOnce() -> T + Send + 'static,
) -> T {
    use std::sync::atomic::Ordering;
    if busy.swap(true, Ordering::AcqRel) {
        return T::default();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = f();
        busy.store(false, Ordering::Release);
        let _ = tx.send(out);
    });
    rx.recv_timeout(std::time::Duration::from_secs(3))
        .unwrap_or_default()
}

/// What the system media session is playing.
#[tauri::command]
pub(crate) async fn media_info() -> Option<MediaInfo> {
    if let Some(known) = last_media() {
        return known;
    }
    // Asked before the first reading landed.
    tauri::async_runtime::spawn_blocking(|| read(true))
        .await
        .unwrap_or_default()
}

/// Run a player button and look at the result right away: some players take a
/// while to announce it.
async fn control(action: impl FnOnce() -> bool + Send + 'static) -> bool {
    let done = tauri::async_runtime::spawn_blocking(|| bounded(&CONTROL_BUSY, action))
        .await
        .unwrap_or(false);
    crate::readings::refresh(crate::readings::Reading::Media);
    done
}

#[tauri::command]
pub(crate) async fn media_toggle() -> bool {
    control(win::media_toggle).await
}

#[tauri::command]
pub(crate) async fn media_next() -> bool {
    control(win::media_next).await
}

#[tauri::command]
pub(crate) async fn media_prev() -> bool {
    control(win::media_prev).await
}

/// Move the song to `position_ms`, when its player allows it.
#[tauri::command]
pub(crate) async fn media_seek(position_ms: u64) -> bool {
    control(move || win::media_seek(position_ms)).await
}

/// Master volume as (percent, muted); None when unavailable.
#[tauri::command]
pub(crate) async fn volume_info() -> Option<(u32, bool)> {
    tauri::async_runtime::spawn_blocking(|| win::volume_get().ok())
        .await
        .unwrap_or_default()
}

// Core Audio calls can stall while the audio service is busy (device switch,
// driver restart), so they stay off the UI thread. AudioRuntime initializes
// COM on the blocking thread. Off the UI thread, two wheel steps can run at
// once, so changes take turns and each applies the newest requested level:
// the last one to run always leaves the newest level set.
static VOLUME_TURN: Mutex<()> = Mutex::new(());
static VOLUME_WANTED: Mutex<(u32, Option<bool>)> = Mutex::new((0, None));

fn apply_volume_request() -> Result<(), String> {
    let (percent, muted) = *VOLUME_WANTED.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    if let Some(muted) = muted {
        return win::volume_set_state(percent, muted);
    }
    let _ = muted;
    win::volume_set(percent)
}

#[tauri::command]
pub(crate) async fn volume_set(pct: u32) -> Result<(), String> {
    *VOLUME_WANTED.lock().unwrap_or_else(|e| e.into_inner()) = (pct, None);
    util::blocking(|| {
        let _turn = VOLUME_TURN.lock().unwrap_or_else(|e| e.into_inner());
        apply_volume_request()?;
        crate::readings::refresh(crate::readings::Reading::Volume);
        Ok(())
    })
    .await?
}

/// Toggle mute; returns the new muted state.
#[tauri::command]
pub(crate) async fn volume_mute() -> Result<bool, String> {
    util::blocking(|| {
        let _turn = VOLUME_TURN.lock().unwrap_or_else(|e| e.into_inner());
        win::volume_mute_toggle()
    })
    .await?
}

#[tauri::command]
pub(crate) async fn app_volumes() -> Result<Vec<win::AppVolume>, String> {
    #[cfg(windows)]
    {
        util::blocking(win::app_volumes).await?
    }
    #[cfg(not(windows))]
    {
        Err("Core Audio requires Windows".into())
    }
}

#[tauri::command]
pub(crate) async fn app_volume_set(id: String, percent: u32, muted: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        util::blocking(move || win::app_volume_set(&id, percent, muted)).await?
    }
    #[cfg(not(windows))]
    {
        let _ = (id, percent, muted);
        Err("Core Audio requires Windows".into())
    }
}

#[tauri::command]
pub(crate) async fn volume_set_state(percent: u32, muted: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        *VOLUME_WANTED.lock().unwrap_or_else(|e| e.into_inner()) = (percent, Some(muted));
        util::blocking(|| {
            let _turn = VOLUME_TURN.lock().unwrap_or_else(|e| e.into_inner());
            apply_volume_request()
        })
        .await?
    }
    #[cfg(not(windows))]
    {
        let _ = (percent, muted);
        Err("Core Audio requires Windows".into())
    }
}
