//! What is playing, the volume, the battery, Do not disturb and the bin: read once, here,
//! for the dock and the notch alike. Windows says when they change; a slow
//! recovery read covers a missed notice. An event goes out only when a reading
//! differs, and carries it, so no window has to ask again.
use crate::config::{self, PinnedApp};
use crate::media::{self, MediaInfo};
use crate::{dnd, metrics, running, win};
use serde::Serialize;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    Media,
    Volume,
    Battery,
    Dnd,
    Trash,
}

static MEDIA_WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
static QUICK_WAKE: OnceLock<Mutex<Sender<Reading>>> = OnceLock::new();

/// Read `what` again now: Windows announced a change, or Booki made one.
pub(crate) fn refresh(what: Reading) {
    let send = |ok: bool| {
        if !ok {
            log::debug!("readings are not running");
        }
    };
    match what {
        Reading::Media => {
            if let Some(tx) = MEDIA_WAKE.get() {
                send(tx.lock().is_ok_and(|tx| tx.send(()).is_ok()));
            }
        }
        _ => {
            if let Some(tx) = QUICK_WAKE.get() {
                send(tx.lock().is_ok_and(|tx| tx.send(what).is_ok()));
            }
        }
    }
}

/// The native signal behind a reading, if it is one of ours.
#[cfg(windows)]
pub(crate) fn for_signal(kind: &str) -> Option<Reading> {
    match kind {
        "media" => Some(Reading::Media),
        "volume" => Some(Reading::Volume),
        "power" => Some(Reading::Battery),
        _ => None,
    }
}

pub(crate) fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if MEDIA_WAKE.set(Mutex::new(tx)).is_ok() {
        let app = app.clone();
        // On its own thread: the media service is the one that can stall.
        std::thread::spawn(move || media_loop(&app, &rx));
    }
    let (tx, rx) = channel();
    if QUICK_WAKE.set(Mutex::new(tx)).is_ok() {
        let app = app.clone();
        std::thread::spawn(move || quick_loop(&app, &rx));
    }
}

/// Remembers what was announced last and announces only what differs.
struct Announced<T> {
    event: &'static str,
    last: Option<T>,
}

impl<T: Serialize + Clone + PartialEq> Announced<T> {
    const fn new(event: &'static str) -> Self {
        Self { event, last: None }
    }
    fn offer(&mut self, app: &AppHandle, now: T) {
        if self.last.as_ref() != Some(&now) {
            let _ = app.emit(self.event, now.clone());
            self.last = Some(now);
        }
    }
}

fn display_on() -> bool {
    #[cfg(windows)]
    {
        win::system_events::DISPLAY_ON.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// How long until the next recovery read of what is playing.
fn media_pause(announced: bool, playing: bool) -> Duration {
    Duration::from_millis(match (announced, playing) {
        (true, _) => 30_000,
        (false, true) => 2500,
        (false, false) => 6000,
    })
}

fn media_loop(app: &AppHandle, wake: &Receiver<()>) {
    let mut last: Option<(Option<MediaInfo>, Instant)> = None;
    let mut asked = true;
    loop {
        if asked || display_on() {
            let now = media::read(asked);
            let changed = match &last {
                None => now.is_some(),
                Some((before, at)) => differs(before.as_ref(), now.as_ref(), at.elapsed()),
            };
            if changed {
                // The cover travels apart, once per picture (`media_art`).
                let light = now.clone().map(|m| MediaInfo { thumb: None, ..m });
                let _ = app.emit("booki://media-changed", MediaEvent { media: light });
            }
            last = Some((now, Instant::now()));
        }
        let playing = matches!(&last, Some((Some(m), _)) if m.playing);
        #[cfg(windows)]
        let announced = win::system_events::MEDIA.load(std::sync::atomic::Ordering::Relaxed);
        #[cfg(not(windows))]
        let announced = false;
        asked = match wake.recv_timeout(media_pause(announced, playing)) {
            Ok(()) => {
                while wake.try_recv().is_ok() {}
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}

/// Wrapped, so "nothing is playing" is a value and not an empty message.
#[derive(Serialize, Clone)]
struct MediaEvent {
    media: Option<MediaInfo>,
}

/// Something worth telling: another track, state or cover, or a jump in the
/// song. The position moving along on its own is not.
fn differs(before: Option<&MediaInfo>, now: Option<&MediaInfo>, elapsed: Duration) -> bool {
    let (before, now) = match (before, now) {
        (None, None) => return false,
        (Some(b), Some(n)) => (b, n),
        _ => return true,
    };
    let same = before.title == now.title
        && before.artist == now.artist
        && before.playing == now.playing
        && before.source == now.source
        && before.art_id == now.art_id
        && before.can_seek == now.can_seek
        && before.duration_ms == now.duration_ms;
    if !same {
        return true;
    }
    match (before.position_ms, now.position_ms) {
        (Some(b), Some(n)) => {
            let expected = if before.playing {
                b + elapsed.as_millis() as u64
            } else {
                b
            };
            expected.abs_diff(n) > 1500
        }
        (b, n) => b.is_some() != n.is_some(),
    }
}

fn quick_loop(app: &AppHandle, wake: &Receiver<Reading>) {
    const LOOK: Duration = Duration::from_secs(10);
    let mut volume = Announced::new("booki://volume-changed");
    let mut battery = Announced::new("booki://battery-changed");
    let mut quiet = Announced::new("booki://dnd-changed");
    let mut trash = Announced::new("booki://trash-changed");
    let mut ticks: u32 = 0;
    let mut wanted = vec![Reading::Volume, Reading::Battery, Reading::Dnd];
    loop {
        for what in wanted.drain(..) {
            match what {
                Reading::Volume => {
                    if let Ok(level) = win::volume_get() {
                        volume.offer(app, level);
                    }
                }
                Reading::Battery => battery.offer(app, metrics::battery_status()),
                Reading::Dnd => {
                    if let Some(on) = dnd::state() {
                        quiet.offer(app, on);
                    }
                }
                Reading::Trash => trash.offer(app, win::trash_count().unwrap_or(0)),
                Reading::Media => {}
            }
        }
        match wake.recv_timeout(LOOK) {
            Ok(what) => {
                wanted.push(what);
                while let Ok(more) = wake.try_recv() {
                    if !wanted.contains(&more) {
                        wanted.push(more);
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) if display_on() => {
                ticks = ticks.wrapping_add(1);
                // Windows does not announce Do not disturb. The others are
                // recovery reads; a desktop PC has no battery to look at.
                wanted.push(Reading::Dnd);
                if ticks.is_multiple_of(3) {
                    wanted.push(Reading::Volume);
                    // Windows does not say either when something is thrown away.
                    let bin = |pin: &PinnedApp| pin.kind == "trash";
                    if config::snapshot().pinned.iter().any(bin) && running::dock_shown(app) {
                        wanted.push(Reading::Trash);
                    }
                }
                if ticks.is_multiple_of(6) && matches!(battery.last, Some((level, _)) if level >= 0)
                {
                    wanted.push(Reading::Battery);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(position_ms: u64, playing: bool) -> MediaInfo {
        MediaInfo {
            title: "Song".into(),
            artist: "Band".into(),
            playing,
            thumb: None,
            art_id: "a".into(),
            position_ms: Some(position_ms),
            duration_ms: Some(200_000),
            can_seek: true,
            source: "player".into(),
        }
    }

    #[test]
    fn a_song_playing_on_is_not_news_and_a_jump_is() {
        let five = Duration::from_secs(5);
        let before = song(10_000, true);
        assert!(!differs(Some(&before), Some(&song(15_200, true)), five));
        assert!(differs(Some(&before), Some(&song(90_000, true)), five));
        assert!(differs(Some(&before), Some(&song(15_000, false)), five));
        let paused = song(10_000, false);
        assert!(!differs(Some(&paused), Some(&song(10_000, false)), five));
        assert!(differs(Some(&paused), None, five));
        assert!(!differs(None, None, five));
        let mut cover = song(15_000, true);
        cover.art_id = "b".into();
        assert!(differs(Some(&before), Some(&cover), five));
    }
}
