//! The Settings window: opening it at a page and drawing what is behind it.
use super::*;

/// Set when the changelog was requested before the settings window existed; the
/// settings page asks for it on mount (`take_pending_changelog`). A plain flag —
/// never a URL hash — so the settings window always loads its normal, known-good
/// URL (a hash in the app URL made the window come up blank on Windows).
pub(crate) static PENDING_CHANGELOG: AtomicBool = AtomicBool::new(false);

/// Tab the settings window should open on (e.g. "apps" from the empty dock's
/// "+" tile). Same read-and-clear pattern as PENDING_CHANGELOG.
pub(crate) static PENDING_TAB: Mutex<Option<String>> = Mutex::new(None);

#[tauri::command]
pub(crate) async fn settings_backdrop(
    app: AppHandle,
    window: WebviewWindow,
    enabled: bool,
    dark: Option<bool>,
) -> bool {
    if window.label() != "settings" {
        return false;
    }
    #[cfg(windows)]
    {
        let native_window = window.clone();
        let hwnd = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
        let (tx, rx) = std::sync::mpsc::channel();
        if app
            .run_on_main_thread(move || {
                let applied =
                    win::platform::settings_backdrop(hwnd, enabled, dark.unwrap_or(false));
                let color = if applied {
                    tauri::window::Color(0, 0, 0, 0)
                } else if dark.unwrap_or(false) {
                    tauri::window::Color(23, 25, 29, 255)
                } else {
                    tauri::window::Color(251, 251, 253, 255)
                };
                let painted = native_window.set_background_color(Some(color)).is_ok();
                if !painted && applied {
                    win::platform::settings_backdrop(hwnd, false, dark.unwrap_or(false));
                }
                let _ = tx.send(applied && painted);
            })
            .is_err()
        {
            return false;
        }
        tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, enabled, dark);
        false
    }
}

// NOTE: commands that CREATE a window must be `async`. A synchronous command
// runs on the main thread, and building a webview needs that same thread to
// pump messages → deadlock on Windows (white window, app frozen).
#[tauri::command]
pub(crate) async fn open_settings(app: AppHandle) {
    open_settings_window(&app);
}

/// Show the "What's new" changelog. To avoid a fragile extra window (which on
/// some setups came up blank and could crash the app), it's shown INSIDE the
/// stable settings window: if settings is open we just signal it; otherwise we
/// set a flag the settings page picks up on mount and open settings normally.
#[tauri::command]
pub(crate) async fn open_changelog(app: AppHandle) {
    if by_rust(Some("news".into())) {
        return;
    }
    if let Some(w) = app.get_webview_window("settings") {
        let _ = app.emit("booki://show-changelog", ());
        bring_settings_forward(&w);
    } else {
        PENDING_CHANGELOG.store(true, Ordering::Relaxed);
        open_settings_window(&app);
    }
}

/// Read-and-clear the "open on the changelog" flag (asked by settings on mount).
#[tauri::command]
pub(crate) fn take_pending_changelog() -> bool {
    PENDING_CHANGELOG.swap(false, Ordering::Relaxed)
}

/// Open settings directly on a specific tab (e.g. "apps").
#[tauri::command]
pub(crate) async fn open_settings_tab(app: AppHandle, tab: String) {
    *PENDING_TAB.lock().unwrap() = Some(tab);
    if let Some(w) = app.get_webview_window("settings") {
        let _ = app.emit("booki://show-tab", ());
        bring_settings_forward(&w);
    } else {
        open_settings_window(&app);
    }
}

/// Read-and-clear the tab settings should show (asked on mount / on signal).
#[tauri::command]
pub(crate) fn take_pending_tab() -> Option<String> {
    PENDING_TAB.lock().unwrap().take()
}

/// Settings are drawn by Rust, as the dock is. Where Rust does not draw (it was
/// chosen so, or did not last on this PC) the page is still here.
fn by_rust(page: Option<String>) -> bool {
    #[cfg(windows)]
    {
        bar::open_prefs(page)
    }
    #[cfg(not(windows))]
    {
        let _ = page;
        false
    }
}

/// The page, because Rust could not draw them. From any thread.
#[cfg(windows)]
pub(crate) fn open_page(app: AppHandle, tab: Option<String>) {
    *PENDING_TAB.lock().unwrap_or_else(|e| e.into_inner()) = tab;
    tauri::async_runtime::spawn(async move { open_settings_url(&app, "settings.html") });
}

pub(crate) fn open_settings_window(app: &AppHandle) {
    let mut tab = PENDING_TAB.lock().unwrap_or_else(|e| e.into_inner());
    // It is forgotten only by who opens there.
    if by_rust(tab.clone()) {
        tab.take();
        return;
    }
    drop(tab);
    open_settings_url(app, "settings.html");
}

/// Bring an existing Settings window forward. `show` alone leaves a minimized
/// window on the taskbar, so opening Settings again looked like it did nothing.
pub(crate) fn bring_settings_forward(window: &WebviewWindow) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// Default Settings size, shrunk to fit small or scaled screens so the title
/// bar and its close button never open off-screen.
pub(crate) fn settings_size(app: &AppHandle) -> (f64, f64) {
    let (mut w, mut h) = (960.0, 760.0);
    if let Some(monitor) = app.primary_monitor().ok().flatten() {
        let scale = monitor.scale_factor().max(1.0);
        let area = monitor.work_area().size;
        // Leave room for the native frame and a little air around it.
        w = f64::min(w, area.width as f64 / scale - 48.0);
        h = f64::min(h, area.height as f64 / scale - 64.0);
    }
    (w.max(520.0), h.max(480.0))
}

/// How Booki's browser starts: what wry passes by itself, one process for all
/// of Booki's pages, and nothing fetched for features no page here uses. The
/// dock and the notch say the same in tauri.conf.json, as they must.
pub(crate) const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --autoplay-policy=no-user-gesture-required \
    --renderer-process-limit=1 --disable-component-update --disable-background-networking";

pub(crate) fn open_settings_url(app: &AppHandle, url: &str) {
    if let Some(existing) = app.get_webview_window("settings") {
        bring_settings_forward(&existing);
        return;
    }
    let (width, height) = settings_size(app);
    let built = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(url.into()))
        .title(native_text::text(native_text::current()).settings_title)
        .inner_size(width, height)
        .min_inner_size(520.0, 480.0)
        .resizable(true)
        .center()
        .decorations(true)
        // Tauri's file-drop handler takes over WebView2's drop target on
        // Windows, so HTML drag and drop never fires in the page. Settings
        // moves apps in and out of groups with it and takes no file drops.
        .disable_drag_drop_handler()
        .additional_browser_args(BROWSER_ARGS)
        .build();
    // NOTE: the settings window is never built transparent: a transparent
    // WebView2 window rendered blank on real Windows. Mica comes afterwards
    // instead (settings_backdrop): DWM's system backdrop behind the window,
    // then only the WebView background is cleared, with a solid fallback.
    #[cfg(windows)]
    if let Ok(w) = &built {
        // Defeat the WebView2 initial-size race: on first paint the webview can
        // come up smaller than the window. Nudge the size a couple of times so
        // it re-lays-out to fill the client area.
        let w2 = w.clone();
        std::thread::spawn(move || {
            for delay in [120u64, 350] {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                if let Ok(sz) = w2.inner_size() {
                    let _ = w2.set_size(PhysicalSize::new(sz.width + 1, sz.height + 1));
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    let _ = w2.set_size(sz);
                }
            }
            let _ = w2.set_focus();
        });
    }
    let _ = &built;
}
