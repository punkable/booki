//! What Windows announces (a copy, a display, a new window, waking up), sent to
//! whoever cares: a service here, or the pages as `booki://…-changed`.
use super::*;

pub(crate) fn start(app: &AppHandle) {
    let handle = app.clone();
    win::system_events::start(std::sync::Arc::new(move |kind| announced(&handle, kind)));
}

/// Runs on a worker, never on the message pump or the UI thread.
fn announced(app: &AppHandle, kind: &str) {
    if kind == "clipboard" && clipboard_feature_active(&config::snapshot()) {
        // The app that copied may still hold the clipboard open. Retry briefly.
        for delay in [0, 20, 60] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if clip_sample() {
                break;
            }
        }
    }
    if matches!(kind, "display" | "resume") {
        reposition_surfaces(app);
        config::announce_change();
        look::settings_moved(app);
    }
    if matches!(kind, "resume" | "display-on") {
        for source in ["media", "volume", "power"] {
            readings::for_signal(source)
                .into_iter()
                .for_each(readings::refresh);
        }
        running::refresh();
    }
    // A headset came or went, or the PC slept meanwhile.
    if matches!(kind, "ready" | "resume") {
        on_screen::devices_moved();
    }
    if kind == "resume" {
        let _ = app.emit("booki://foreground-changed", ());
    }
    // Read once here and sent with the event, instead of every window asking
    // Windows the same thing.
    if let Some(reading) = readings::for_signal(kind) {
        readings::refresh(reading);
        return;
    }
    if kind == "preferences" {
        look::settings_moved(app);
        return;
    }
    if kind == "windows" {
        running::refresh();
        return;
    }
    if kind == "catalog" {
        CATALOG_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    let event = format!("booki://{kind}-changed");
    let _ = match kind {
        "energy-saver" => app.emit(&event, win::system_events::energy_saver()),
        "attention" => app.emit(&event, win::system_events::attention_windows()),
        _ => app.emit(&event, ()),
    };
}
