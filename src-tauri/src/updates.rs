//! Getting ready for an update: one at a time, with a backup of the settings.
use super::*;
#[cfg(windows)]
use host::renew::{self, Newer};
pub(crate) fn quiet_update_supported() -> bool {
    win::quiet_update_supported()
}

pub(crate) static UPDATE_LOCK: AtomicBool = AtomicBool::new(false);
pub(crate) fn acquire_update_lock() -> bool {
    UPDATE_LOCK
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
}
pub(crate) fn release_update_lock() {
    UPDATE_LOCK.store(false, Ordering::SeqCst);
}
pub(crate) async fn prepare_update() -> Result<(), String> {
    if !UPDATE_LOCK.load(Ordering::SeqCst) {
        return Err("No update session".into());
    }
    if !win::quiet_update_supported() {
        return Err("This copy was not installed with the installer of Booki".into());
    }
    crate::host::spawn_blocking(config::backup_for_update)
        .await
        .map_err(|e| e.to_string())?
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
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((newer, None));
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
    let newer = {
        let found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
        found.as_ref().map(|(newer, _)| newer.clone())
    };
    let newer = newer.ok_or("there is no update")?;
    if !acquire_update_lock() {
        return Err("an update is already going on".into());
    }
    let one = newer.clone();
    let file = util::blocking(move || renew::bring(&one, tells)).await;
    match file.and_then(|file| file) {
        Ok(file) => {
            let version = newer.version.clone();
            *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((newer, Some(file)));
            Ok(version)
        }
        Err(error) => {
            release_update_lock();
            Err(error)
        }
    }
}

/// Put it in place, with a backup of the settings: Booki starts again.
#[cfg(windows)]
pub(crate) async fn put() -> Result<(), String> {
    prepare_update().await?;
    let found = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((newer, Some(file))) = found else {
        return Err("the update is not here".into());
    };
    util::blocking(move || renew::put(&newer, &file)).await?
}
