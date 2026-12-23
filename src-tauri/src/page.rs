//! The pages of the dock and the notch, while Rust draws both. Each exists
//! only when it has something to do: it is made for it, told what it is, and
//! closed once nothing of it has been used for a while. With none left,
//! Windows gives back everything a browser takes.
#![cfg_attr(not(windows), allow(dead_code))]
use serde_json::Value;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

/// Unused for this long, a page goes.
const IDLE: Duration = Duration::from_secs(45);
/// One that never says it is ready is no use.
const STUCK: Duration = Duration::from_secs(20);
const LABELS: [&str; 2] = ["dock", "notch"];

struct Page {
    ready: bool,
    /// Being made since then.
    making: Option<Instant>,
    /// What it is told as soon as it can hear.
    waiting: Vec<(String, Value)>,
    /// Since when nothing of it is used. None: it is being used.
    idle: Option<Instant>,
}

impl Page {
    const fn new() -> Self {
        Self {
            ready: false,
            making: None,
            waiting: Vec::new(),
            idle: None,
        }
    }

    /// Whether it can go now.
    fn done(&self, now: Instant) -> bool {
        self.ready && self.waiting.is_empty() && self.idle.is_some_and(|since| now >= since + IDLE)
    }
}

static PAGES: Mutex<[Page; 2]> = Mutex::new([Page::new(), Page::new()]);
static WINDOWS: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];
/// Grows each time a page comes or goes: who keeps its window looks again.
static CHANGES: AtomicU32 = AtomicU32::new(0);

fn index(label: &str) -> usize {
    usize::from(label == LABELS[1])
}
fn with<T>(label: &str, act: impl FnOnce(&mut Page) -> T) -> T {
    let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    act(&mut pages[index(label)])
}

/// Its window, or 0. Asks nobody.
pub(crate) fn window(label: &str) -> isize {
    WINDOWS[index(label)].load(Ordering::Acquire)
}
pub(crate) fn changes() -> u32 {
    CHANGES.load(Ordering::Acquire)
}
pub(crate) fn ready(label: &str) -> bool {
    with(label, |page| page.ready)
}

/// A page was made, at the start or later.
pub(crate) fn made(page: &WebviewWindow) {
    #[cfg(windows)]
    let window = page.hwnd().map_or(0, |window| window.0 as isize);
    #[cfg(not(windows))]
    let window = 0;
    WINDOWS[index(page.label())].store(window, Ordering::Release);
    CHANGES.fetch_add(1, Ordering::AcqRel);
}

/// Have it there, as something is about to be asked of it.
pub(crate) fn prepare(app: &AppHandle, label: &'static str) {
    let make = with(label, |page| {
        page.idle = page.idle.map(|_| Instant::now());
        let stuck = page.making.is_some_and(|since| since.elapsed() > STUCK);
        let missing = !page.ready && (page.making.is_none() || stuck);
        if missing {
            page.making = Some(Instant::now());
        }
        missing
    });
    // The first is made by Tauri itself and is on its way.
    if !make || app.get_webview_window(label).is_some() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let windows = &app.config().app.windows;
        let Some(config) = windows.iter().find(|window| window.label == label) else {
            return;
        };
        let built = WebviewWindowBuilder::from_config(&app, config).and_then(|page| page.build());
        match built {
            Ok(page) => crate::startup::dress(&app, &page),
            Err(error) => {
                log::error!("The {label} page was not made: {error}");
                with(label, |page| page.making = None);
            }
        }
    });
}

/// Tell a page something. It is made first if it is not there.
pub(crate) fn tell(app: &AppHandle, label: &'static str, event: &str, what: Value) {
    let now = with(label, |page| {
        page.idle = page.idle.map(|_| Instant::now());
        if !page.ready {
            page.waiting.push((event.into(), what.clone()));
        }
        page.ready
    });
    if now {
        let _ = app.emit(event, what);
    } else {
        prepare(app, label);
    }
}

/// It is listening.
#[tauri::command]
pub(crate) fn page_ready(window: WebviewWindow) {
    let label = window.label();
    if !LABELS.contains(&label) {
        return;
    }
    let waiting = with(label, |page| {
        page.ready = true;
        page.making = None;
        page.idle = Some(Instant::now());
        std::mem::take(&mut page.waiting)
    });
    for (event, what) in waiting {
        let _ = window.app_handle().emit(&event, what);
    }
    crate::bar::page_came(label);
}

/// Whether something of it is being used.
pub(crate) fn used(label: &str, used: bool) {
    with(label, |page| match used {
        true => page.idle = None,
        false if page.idle.is_none() => page.idle = Some(Instant::now()),
        false => {}
    });
}

/// Close what is not used. The windows that stay for it look now and then.
pub(crate) fn tidy(app: &AppHandle) {
    let now = Instant::now();
    for label in LABELS {
        let goes = with(label, |page| {
            let goes = page.done(now);
            if goes {
                page.ready = false;
                page.idle = None;
            }
            goes
        });
        if !goes {
            continue;
        }
        WINDOWS[index(label)].store(0, Ordering::Release);
        CHANGES.fetch_add(1, Ordering::AcqRel);
        if label == "dock" {
            crate::on_screen::follow(0, Vec::new());
        }
        if let Some(page) = app.get_webview_window(label) {
            log::info!("The {label} page has nothing to do and goes");
            if let Err(error) = page.destroy() {
                log::warn!("The {label} page stays: {error}");
            }
        }
    }
}

/// When there is something to close.
pub(crate) fn next_tidy() -> Option<Instant> {
    let pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    let due = |page: &Page| page.idle.filter(|_| page.ready).map(|since| since + IDLE);
    pages.iter().filter_map(due).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_goes_only_when_it_has_heard_everything_and_nobody_uses_it() {
        let now = Instant::now();
        let mut page = Page::new();
        assert!(!page.done(now + IDLE * 2), "it is not even there");
        page.ready = true;
        assert!(!page.done(now + IDLE * 2), "it is being used");
        page.idle = Some(now);
        assert!(!page.done(now + IDLE / 2));
        assert!(page.done(now + IDLE));
        page.waiting.push(("booki://reminder".into(), Value::Null));
        assert!(!page.done(now + IDLE));
    }
}
