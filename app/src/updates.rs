//! Getting ready for an update: one at a time, with a backup of the settings.
use super::*;
#[cfg(windows)]
use host::renew::{self, Newer};
pub(crate) fn quiet_update_supported() -> bool {
    win::quiet_update_supported()
}

/// One thing at a time: bringing it, or putting it in place.
#[cfg(windows)]
static BUSY: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
struct Turn;
#[cfg(windows)]
impl Turn {
    fn take() -> Result<Self, String> {
        match BUSY.swap(true, Ordering::AcqRel) {
            true => Err("an update is already going on".into()),
            false => Ok(Self),
        }
    }
}
#[cfg(windows)]
impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

/// The update of Booki itself: what was found, and its file once it is here.
#[cfg(windows)]
static FOUND: Mutex<Option<(Newer, Option<Vec<u8>>)>> = Mutex::new(None);

#[cfg(windows)]
pub(crate) async fn look() -> bar::Update {
    use bar::Update;
    let found = util::blocking(renew::look).await.and_then(|found| found);
    match found {
        Ok(None) => Update::None,
        Ok(Some(newer)) => {
            let version = newer.version.clone();
            let mut kept = FOUND.lock().unwrap_or_else(|e| e.into_inner());
            // One that was brought already is not thrown away for looking again.
            if kept.as_ref().is_none_or(|(had, _)| *had != newer) {
                *kept = Some((newer, None));
            }
            drop(kept);
            Update::There(version, quiet_update_supported())
        }
        Err(error) => {
            log::warn!("Looking for an update of Booki: {error}");
            Update::Failed
        }
    }
}

/// Bring it, saying how much of it there is. Its signature is checked.
#[cfg(windows)]
pub(crate) async fn get(tells: impl Fn(Option<f32>) + Send + 'static) -> Result<String, String> {
    let _turn = Turn::take()?;
    let found = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (newer, file) = found.ok_or("there is no update")?;
    let version = newer.version.clone();
    if file.is_some() {
        return Ok(version);
    }
    let one = newer.clone();
    let file = util::blocking(move || renew::bring(&one, tells)).await??;
    *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((newer, Some(file)));
    Ok(version)
}

/// Put it in place, with a backup of the settings: Booki starts again.
#[cfg(windows)]
pub(crate) async fn put() -> Result<(), String> {
    let _turn = Turn::take()?;
    if !quiet_update_supported() {
        return Err("This copy was not installed with the installer of Booki".into());
    }
    util::blocking(config::backup_for_update).await??;
    let found = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((newer, Some(file))) = found else {
        return Err("the update is not here".into());
    };
    util::blocking(move || renew::put(&newer, &file)).await?
}
