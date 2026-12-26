//! Booki's own update, from looking for it to putting it in place. There is one
//! state of it, whoever looks: its page in Settings, the notch and the notes
//! beside the dock tell the same, and it goes on with all of them shut.
#[cfg(windows)]
use crate::bar::{self, Offer, Step, Update};
#[cfg(windows)]
use crate::host::renew::{self, Newer};
#[cfg(windows)]
use crate::{config, util, win};
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
#[cfg(windows)]
use std::sync::Mutex;
use std::time::Duration;

/// What the notch calls its download by.
pub(crate) const JOB: &str = "booki-update";

/// Nobody has used the PC for this long: Booki may start again.
const CALM: Duration = Duration::from_secs(10 * 60);

/// Whether nobody would notice that the dock goes and comes: nobody has touched
/// anything for a while, nor is watching something or counting on it.
fn is_calm(idle: Duration, watching: bool, counting: bool) -> bool {
    idle >= CALM && !watching && !counting
}

/// "4 s left" of what is still to come, once it is known how it goes.
#[cfg_attr(not(windows), allow(dead_code))]
fn left(here: u64, whole: Option<u64>, gone: Duration) -> Option<u32> {
    let whole = whole.filter(|whole| *whole > here && here > 0)?;
    let gone = gone.as_secs_f64();
    if gone < 1.0 {
        return None;
    }
    let left = (whole - here) as f64 * gone / here as f64;
    Some(left.ceil().min(3599.0) as u32)
}

#[cfg(windows)]
pub(crate) fn quiet_update_supported() -> bool {
    win::quiet_update_supported()
}

/// How it is, what was found, and its file with the copy of the settings that
/// was made for it, once they are here.
#[cfg(windows)]
static STATE: Mutex<Update> = Mutex::new(Update::Unknown);
#[cfg(windows)]
static FOUND: Mutex<Option<Newer>> = Mutex::new(None);
#[cfg(windows)]
type Here = (Newer, Vec<u8>, Option<PathBuf>);
#[cfg(windows)]
static FILE: Mutex<Option<Here>> = Mutex::new(None);
/// When the list was read last, in milliseconds.
#[cfg(windows)]
static LOOKED: AtomicI64 = AtomicI64::new(0);
#[cfg(windows)]
static STOP: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static BUSY: AtomicBool = AtomicBool::new(false);

/// One thing at a time: bringing it, or putting it in place.
#[cfg(windows)]
struct Turn;
#[cfg(windows)]
impl Turn {
    fn take() -> Option<Self> {
        (!BUSY.swap(true, Ordering::AcqRel)).then_some(Self)
    }
}
#[cfg(windows)]
impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

#[cfg(windows)]
fn locked<T>(of: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(windows)]
pub(crate) fn state() -> Update {
    // This edition is not updated by itself; the tests give it a list.
    if cfg!(booki_dev) && std::env::var_os("BOOKI_UPDATE_LIST").is_none() {
        return Update::Dev;
    }
    locked(&STATE).clone()
}

#[cfg(windows)]
pub(crate) fn looked() -> i64 {
    LOOKED.load(Ordering::Relaxed)
}

#[cfg(windows)]
fn set(now: Update) {
    *locked(&STATE) = now.clone();
    bar::update_is(now);
}

#[cfg(windows)]
fn offer(of: &Newer) -> Offer {
    Offer {
        version: of.version.clone(),
        size: of.size,
        news: of.news.clone(),
        own: quiet_update_supported() || cfg!(booki_dev),
        skipped: config::snapshot().skipped_update == of.version,
        trouble: None,
    }
}

/// Look for a newer one. By itself it says nothing until there is one, nor
/// that it could not look.
#[cfg(windows)]
pub(crate) async fn look(asked: bool) {
    let before = state();
    if matches!(
        before,
        Update::Dev | Update::Looking | Update::Coming(..) | Update::Ready(..)
    ) {
        return;
    }
    if asked {
        set(Update::Looking);
    }
    let found = util::blocking(renew::look).await.and_then(|found| found);
    if let Err(error) = &found {
        log::warn!("Looking for an update of Booki: {error}");
        if asked {
            set(Update::Failed);
        }
        return;
    }
    LOOKED.store(crate::clock::now_ms(), Ordering::Relaxed);
    // It was asked for meanwhile.
    if BUSY.load(Ordering::Acquire) {
        return;
    }
    let Ok(Some(newer)) = found else {
        return set(Update::None);
    };
    *locked(&FOUND) = Some(newer.clone());
    set(Update::There(offer(&newer)));
}

/// Bring it, check that it is ours and keep a copy of the settings: then it is
/// ready, and waits to be put in place.
#[cfg(windows)]
pub(crate) async fn get() {
    let Some(_turn) = Turn::take() else { return };
    let Some(newer) = locked(&FOUND).clone() else {
        return;
    };
    let mut offer = offer(&newer);
    offer.skipped = false;
    STOP.store(false, Ordering::Release);
    let done = bring(&newer, &offer).await;
    notch(&offer.version, done.is_ok().then_some(true), None);
    match done {
        Ok(()) => set(Update::Ready(offer, false)),
        Err((why, error)) => {
            if error != renew::STOPPED {
                log::warn!("The update did not come: {error}");
                offer.trouble = Some(why);
            }
            set(Update::There(offer));
        }
    }
}

/// What went wrong is told by one of the words, and its reason to the log.
#[cfg(windows)]
async fn bring(newer: &Newer, offer: &Offer) -> Result<(), (&'static str, String)> {
    let had = locked(&FILE).take().filter(|(had, ..)| had == newer);
    let file = match had {
        Some((_, file, _)) => file,
        None => {
            let step = Step::Brings {
                here: 0,
                whole: offer.size,
                left: None,
            };
            set(Update::Coming(offer.clone(), step));
            let (one, told) = (newer.clone(), offer.clone());
            let since = std::time::Instant::now();
            let tells = move |here: u64, whole: Option<u64>| {
                if STOP.load(Ordering::Acquire) {
                    return false;
                }
                let whole = whole.or((told.size > 0).then_some(told.size));
                let step = Step::Brings {
                    here,
                    whole: whole.unwrap_or(0),
                    left: left(here, whole, since.elapsed()),
                };
                notch(&told.version, None, step.part());
                set(Update::Coming(told.clone(), step));
                true
            };
            let file = util::blocking(move || renew::bring(&one, tells)).await;
            let file = file.and_then(|file| file);
            let file = file.map_err(|error| ("updates.noBring", error))?;
            set(Update::Coming(offer.clone(), Step::Checks));
            let one = newer.clone();
            let checks = move || renew::is_ours(&one, &file).map(|()| file);
            let file = util::blocking(checks).await.and_then(|file| file);
            file.map_err(|error| ("updates.noCheck", error))?
        }
    };
    set(Update::Coming(offer.clone(), Step::Keeps));
    let copy = util::blocking(|| config::backup_for_update(None)).await;
    let copy = copy.and_then(|copy| copy);
    let (copy, error) = match copy {
        Ok(copy) => (Some(copy), None),
        Err(error) => (None, Some(error)),
    };
    *locked(&FILE) = Some((newer.clone(), file, copy));
    error.map_or(Ok(()), |error| Err(("updates.noCopy", error)))
}

/// Told by the notch as any other download.
#[cfg(windows)]
fn notch(version: &str, done: Option<bool>, part: Option<f32>) {
    use crate::plugin_tools::{DownloadEvent, Goes};
    let state = match (done, part) {
        (Some(true), _) => Goes::Done,
        (_, Some(_)) => Goes::On,
        _ => Goes::Stopped,
    };
    bar::hear(bar::News::Download(DownloadEvent {
        id: JOB.into(),
        state,
        percent: part.map_or(-1.0, |part| f64::from(part) * 100.0),
        title: format!("Booki {version}"),
        ..Default::default()
    }));
}

#[cfg(windows)]
pub(crate) fn stop() {
    STOP.store(true, Ordering::Release);
}

/// Not this one: it is not told again, and its page still has it.
#[cfg(windows)]
pub(crate) fn skip(skips: bool) {
    let Update::There(mut offer) = state() else {
        return;
    };
    let version = if skips {
        offer.version.clone()
    } else {
        String::new()
    };
    let kept = config::update(|cfg| {
        cfg.skipped_update = version;
        Ok(())
    });
    if let Err(error) = kept {
        log::warn!("What is skipped was not kept: {error}");
    }
    bar::look_again();
    offer.skipped = skips;
    set(Update::There(offer));
}

/// Put it in place, with a copy of the settings as they are now: Booki starts
/// again.
#[cfg(windows)]
pub(crate) async fn put() -> bool {
    let Some(_turn) = Turn::take() else {
        return false;
    };
    let Update::Ready(mut offer, _) = state() else {
        return false;
    };
    let done = put_now().await;
    if let Err(error) = &done {
        log::warn!("The update was not put: {error}");
        offer.trouble = Some("updates.noPut");
        set(Update::Ready(offer, false));
    }
    done.is_ok()
}

#[cfg(windows)]
async fn put_now() -> Result<(), String> {
    if !quiet_update_supported() {
        return Err("this copy was not installed with the installer of Booki".into());
    }
    let last = locked(&FILE).as_ref().and_then(|(.., copy)| copy.clone());
    let copy = util::blocking(move || config::backup_for_update(last.as_deref())).await??;
    let kept = {
        let mut file = locked(&FILE);
        let (newer, bytes, kept) = file.as_mut().ok_or("the update is not here")?;
        *kept = Some(copy);
        (newer.clone(), bytes.clone())
    };
    util::blocking(move || renew::put(&kept.0, &kept.1)).await?
}

/// Put it by itself once nobody uses the PC, or not any more.
#[cfg(windows)]
pub(crate) fn when_calm(waits: bool) {
    let Update::Ready(mut offer, before) = state() else {
        return;
    };
    offer.trouble = None;
    set(Update::Ready(offer, waits));
    if !waits || before {
        return;
    }
    static WATCHES: AtomicBool = AtomicBool::new(false);
    if WATCHES.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| loop {
        let waits = || matches!(state(), Update::Ready(_, true));
        while waits() {
            if calm_now() && waits() {
                log::info!("Nobody uses the PC: the update is put in place");
                crate::host::block_on(put());
            }
            std::thread::sleep(Duration::from_secs(20));
        }
        WATCHES.store(false, Ordering::Release);
        // It may have been asked for again as this one went.
        if !waits() || WATCHES.swap(true, Ordering::AcqRel) {
            return;
        }
    });
}

#[cfg(windows)]
fn calm_now() -> bool {
    let place = win::foreground_place(crate::dock_window::anchor());
    let now = crate::clock::now_ms();
    let counts = |pin: &config::PinnedApp| {
        let ends = pin
            .style
            .as_ref()
            .and_then(|style| style["endsAt"].as_i64());
        ends.is_some_and(|ends| ends > now)
    };
    let cfg = config::snapshot();
    let mut pins = cfg.pinned.iter();
    let counting = pins.any(|pin| counts(pin) || pin.children.iter().any(counts));
    is_calm(
        win::idle_for(),
        matches!(place, "video" | "game"),
        counting || crate::plugin_tools::at_work(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_again_only_when_nobody_would_notice() {
        assert!(is_calm(CALM, false, false));
        assert!(!is_calm(CALM - Duration::from_secs(1), false, false));
        assert!(!is_calm(CALM * 9, true, false), "a film");
        assert!(!is_calm(CALM * 9, false, true), "a timer, or a download");
    }

    #[test]
    fn what_is_left_is_told_once_it_is_known() {
        let secs = Duration::from_secs;
        assert_eq!(left(0, Some(10), secs(5)), None);
        assert_eq!(left(1, Some(10), Duration::from_millis(300)), None);
        assert_eq!(left(5, None, secs(5)), None);
        assert_eq!(left(5, Some(10), secs(5)), Some(5));
        assert_eq!(left(10, Some(10), secs(5)), None);
    }
}
