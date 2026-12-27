//! What is playing (Windows' media session), and Bluetooth's switch.
use base64::Engine;

/// Snapshot of whatever the system media session is playing (Spotify, browser…).
pub(crate) struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Album art as a data URI, when the source exposes one.
    pub thumb: Option<String>,
    /// Playback position and track length in milliseconds, when the source
    /// publishes a timeline (many browsers and some players do not).
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    /// The player accepts a new position from outside.
    pub can_seek: bool,
    /// The player says that it is a video. Browsers say that all is music.
    pub video: bool,
    /// App that owns the session (AppUserModelID, lowercased), to match a pinned app.
    pub source: String,
}

// Each query owns only its initialization reference; borrowed apartments remain intact.
pub(crate) struct MediaRuntime(bool);

impl MediaRuntime {
    pub(crate) fn new() -> Self {
        use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
        Self(unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() })
    }
}

impl Drop for MediaRuntime {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::WinRT::RoUninitialize();
            }
        }
    }
}

pub(crate) fn media_session(
) -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .join()
        .ok()?;
    mgr.GetCurrentSession().ok()
}

/// Position and length of the current track. The source reports its position
/// only now and then, so a playing track is advanced by the time elapsed
/// since that report.
pub(crate) fn media_timeline(
    session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
    playing: bool,
) -> (Option<u64>, Option<u64>) {
    let Ok(tl) = session.GetTimelineProperties() else {
        return (None, None);
    };
    let ticks = |d: windows::Foundation::TimeSpan| (d.Duration.max(0) / 10_000) as u64;
    let start = tl.StartTime().map(ticks).unwrap_or(0);
    let end = tl.EndTime().map(ticks).unwrap_or(0);
    let duration = end.saturating_sub(start);
    if duration < 1_000 {
        return (None, None);
    }
    let mut position = tl.Position().map(ticks).unwrap_or(0).saturating_sub(start);
    if playing {
        // DateTime counts 100 ns ticks since 1601-01-01.
        const UNIX_TO_1601: i64 = 116_444_736_000_000_000;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64 / 100 + UNIX_TO_1601)
            .unwrap_or(0);
        if let Ok(updated) = tl.LastUpdatedTime() {
            if updated.UniversalTime > 0 && now > updated.UniversalTime {
                position += ((now - updated.UniversalTime) / 10_000) as u64;
            }
        }
    }
    (Some(position.min(duration)), Some(duration))
}

/// `want_cover(title, artist)` decides whether this track's cover is loaded.
pub(crate) fn media_now_playing(want_cover: &dyn Fn(&str, &str) -> bool) -> Option<MediaSnapshot> {
    let _runtime = MediaRuntime::new();
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    use windows::Storage::Streams::DataReader;
    let session = media_session()?;
    let info = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = info.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = info.Artist().map(|s| s.to_string()).unwrap_or_default();
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    let playback = session.GetPlaybackInfo().ok();
    let playing = playback
        .as_ref()
        .and_then(|p| p.PlaybackStatus().ok())
        .is_some_and(|s| s == Status::Playing);
    let video = playback
        .as_ref()
        .and_then(|p| p.PlaybackType().ok()?.Value().ok())
        .is_some_and(|kind| kind == windows::Media::MediaPlaybackType::Video);
    let can_seek = playback
        .and_then(|p| p.Controls().ok())
        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
        .unwrap_or(false);
    let thumb = (|| {
        if !want_cover(&title, &artist) {
            return None;
        }
        let stream = info.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().unwrap_or(0);
        if size > 2_000_000 {
            return None; // unreasonably big for album art
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        // Some sources (e.g. browser tabs) report Size()==0 — ask for a chunk
        // and read whatever actually arrived.
        let want: u32 = if size == 0 { 500_000 } else { size as u32 };
        reader.LoadAsync(want).ok()?.join().ok()?;
        let got = reader.UnconsumedBufferLength().ok()? as usize;
        if got == 0 {
            return None;
        }
        let mut bytes = vec![0u8; got];
        reader.ReadBytes(&mut bytes).ok()?;
        let mime = if bytes.starts_with(&[0x89, b'P']) {
            "png"
        } else {
            "jpeg"
        };
        Some(format!(
            "data:image/{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ))
    })();
    let (position_ms, duration_ms) = media_timeline(&session, playing);
    let source = session
        .SourceAppUserModelId()
        .map(|s| s.to_string().to_lowercase())
        .unwrap_or_default();
    Some(MediaSnapshot {
        title,
        artist,
        playing,
        thumb,
        position_ms,
        duration_ms,
        can_seek: can_seek && duration_ms.is_some(),
        video,
        source,
    })
}

/// The Bluetooth radio's state (Some(true) = on), switching it first when
/// `set` asks to. None when the PC has no Bluetooth radio.
pub(crate) fn bluetooth_radio(set: Option<bool>) -> Option<bool> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let _runtime = MediaRuntime::new();
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    let radio = radios
        .into_iter()
        .find(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth))?;
    if let Some(on) = set {
        let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
        let state = if on { RadioState::On } else { RadioState::Off };
        let _ = radio.SetStateAsync(state).and_then(|op| op.join());
    }
    radio.State().ok().map(|s| s == RadioState::On)
}

/// Toggle play/pause on the current system media session.
pub(crate) fn media_toggle() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TryTogglePlayPauseAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

/// Move the current track to `position_ms` from its start.
pub(crate) fn media_seek(position_ms: u64) -> bool {
    let _runtime = MediaRuntime::new();
    let Some(session) = media_session() else {
        return false;
    };
    let Ok(timeline) = session.GetTimelineProperties() else {
        return false;
    };
    let ticks = |span: windows::core::Result<windows::Foundation::TimeSpan>| {
        span.map(|s| s.Duration.max(0)).unwrap_or(0)
    };
    let (start, end) = (ticks(timeline.StartTime()), ticks(timeline.EndTime()));
    // 100 ns ticks, counted from where the track's own timeline starts.
    let wanted = start.saturating_add((position_ms as i64).saturating_mul(10_000));
    session
        .TryChangePlaybackPositionAsync(wanted.clamp(start, end.max(start)))
        .and_then(|op| op.join())
        .unwrap_or(false)
}

/// Skip to the next track on the current system media session.
pub(crate) fn media_next() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TrySkipNextAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

/// Skip to the previous track on the current system media session.
pub(crate) fn media_prev() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TrySkipPreviousAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod apartment_tests {
    use super::super::AudioRuntime;
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Com::{CoUninitialize, COINIT_MULTITHREADED};

    #[test]
    fn scoped_audio_and_media_queries_release_owned_references_and_keep_borrowed_apartments() {
        std::thread::spawn(|| unsafe {
            {
                let _audio = AudioRuntime::new();
            }
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
            CoUninitialize();
            {
                let _media = MediaRuntime::new();
            }
            assert!(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
            CoUninitialize();
            assert!(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
            for _ in 0..10 {
                let _audio = AudioRuntime::new();
                let _media = MediaRuntime::new();
            }
            // The caller's STA must still exist after both borrowed scopes end.
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_err());
            CoUninitialize();
            // No leaked initialization references prevent switching afterward.
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
            CoUninitialize();
        })
        .join()
        .unwrap();
    }
}
