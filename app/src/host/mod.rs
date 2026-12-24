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

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, OnceLock, RwLock};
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

// ───────────────────────────── What is told ─────────────────────────────

type Hears = Arc<dyn Fn(&Value) + Send + Sync>;
static EARS: RwLock<Option<HashMap<String, Vec<Hears>>>> = RwLock::new(None);

/// Booki itself, for who has to tell something to the rest of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AppHandle;

impl AppHandle {
    /// Tell it to whoever listens, here and now.
    pub(crate) fn emit(&self, event: &str, what: impl Serialize) -> Result<(), serde_json::Error> {
        let all = {
            let ears = EARS.read().unwrap_or_else(|e| e.into_inner());
            ears.as_ref().and_then(|ears| ears.get(event).cloned())
        };
        let Some(all) = all else { return Ok(()) };
        let what = serde_json::to_value(what)?;
        all.iter().for_each(|hears| hears(&what));
        Ok(())
    }
    pub(crate) fn listen(&self, event: &str, hears: impl Fn(&Value) + Send + Sync + 'static) {
        let mut ears = EARS.write().unwrap_or_else(|e| e.into_inner());
        let ears = ears.get_or_insert_with(HashMap::new);
        ears.entry(event.into()).or_default().push(Arc::new(hears));
    }
    /// End, once what is being done is done.
    pub(crate) fn exit(&self) {
        #[cfg(windows)]
        place::end();
    }
}

/// The last things, whichever way it ends.
fn ending() {
    log::info!("Booki ends");
    // Never leave Do not disturb on after Booki is gone.
    crate::dnd::restore();
    #[cfg(windows)]
    crate::bar::guard::lasted();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn what_is_told_is_heard_by_who_listens_to_it() {
        static SUM: AtomicU32 = AtomicU32::new(0);
        let app = AppHandle;
        for _ in 0..2 {
            app.listen("test-sum", |what| {
                SUM.fetch_add(what["n"].as_u64().unwrap() as u32, Ordering::Relaxed);
            });
        }
        app.emit("test-sum", serde_json::json!({ "n": 3 })).unwrap();
        app.emit("test-other", serde_json::json!({ "n": 9 }))
            .unwrap();
        assert_eq!(SUM.load(Ordering::Relaxed), 6);
    }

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
