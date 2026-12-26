//! What a program needs of its system besides what it draws: a thread that
//! waits for Windows, the icon by the clock, shortcuts, asking for a file, a
//! log, being only one, and hearing of its own changes.
#[cfg(windows)]
mod dialog;
mod diary;
pub(crate) mod keys;
#[cfg(windows)]
pub(crate) mod place;
pub(crate) mod renew;

use std::future::Future;
use std::sync::OnceLock;
use tokio::runtime::{Builder, Runtime};
pub(crate) use tokio::task::JoinHandle;

#[cfg(windows)]
pub(crate) use dialog::{pick, save};
pub(crate) use diary::begin as begin_diary;
#[cfg(windows)]
pub(crate) use place::{follow_language, only_one, run};

/// "Booki", or "Booki Dev": its data, its programs and its installers.
pub(crate) const NAME: &str = env!("BOOKI_RUN");
/// What Windows knows it by.
pub(crate) const ID: &str = env!("BOOKI_ID");

// ───────────────────────────────── Work ─────────────────────────────────

/// Two threads for what waits, and the ones that block when they are needed.
fn runtime() -> &'static Runtime {
    static ALL: OnceLock<Runtime> = OnceLock::new();
    ALL.get_or_init(|| {
        Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("booki-work")
            // One that is idle goes sooner than usual.
            .thread_keep_alive(std::time::Duration::from_secs(5))
            .build()
            .expect("Windows gives Booki its threads")
    })
}
pub(crate) fn spawn<F>(work: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    runtime().spawn(work)
}
pub(crate) fn spawn_blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> JoinHandle<T> {
    runtime().spawn_blocking(work)
}
pub(crate) fn block_on<F: Future>(work: F) -> F::Output {
    runtime().block_on(work)
}

/// End, once what is being done is done.
pub(crate) fn exit() {
    #[cfg(windows)]
    place::end();
}

/// The last things, whichever way it ends.
fn ending() {
    log::info!("Booki ends");
    // Never leave Do not disturb on after Booki is gone.
    crate::dnd::restore();
    if let Err(error) = crate::config::flush() {
        log::error!("the last change was not written: {error}");
    }
    crate::brain::keep();
    #[cfg(windows)]
    crate::bar::guard::lasted();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_done_apart_and_can_be_waited_for() {
        let all = async {
            let far = spawn(async { 20 });
            let near = spawn_blocking(|| 1);
            far.await.unwrap() + near.await.unwrap()
        };
        assert_eq!(block_on(all), 21);
    }
}
