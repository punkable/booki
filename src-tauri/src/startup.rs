//! The first moments: logging a crash, making room at sign-in, and putting the
//! windows where they belong.
use super::*;

/// Append any panic (with location + version + timestamp) to a crash log next to
/// the config, written directly so it survives even if logging is down. With
/// `panic = "abort"` this runs just before the process exits, turning an opaque
/// crash into a debuggable line the user can send us.
pub(crate) fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".into());
        let line = format!(
            "[t={secs}] Booki {} panicked at {loc}: {info}\n",
            env!("CARGO_PKG_VERSION")
        );
        let dir = config::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let crash_path = dir.join("crash.log");
        // Start fresh if a crash-loop ever bloated the file — never grow unbounded.
        let too_big = std::fs::metadata(&crash_path)
            .map(|m| m.len() > 128 * 1024)
            .unwrap_or(false);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(!too_big)
            .truncate(too_big)
            .write(true)
            .open(&crash_path)
        {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
        log::error!("{line}");
        prev(info);
    }));
}

/// Sign-in is the busiest minute Windows has. Show the dock at once, but let
/// every other startup app win any contest for the CPU until things settle.
#[cfg(windows)]
pub(crate) fn step_back_at_sign_in() {
    win::set_background_priority(true);
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(60));
        win::set_background_priority(false);
    });
}

/// With "start with Windows" on, point its entry at this executable, in case
/// the app was moved or reinstalled. Writes nothing when the person turned
/// Booki off in Task Manager.
pub(crate) fn repair_autostart() {
    if config::load().autostart {
        if let Ok(exe) = std::env::current_exe() {
            let _ = win::repair_autostart(&exe.to_string_lossy());
        }
    }
}

/// The windows are created visible but far off-screen (tauri.conf.json):
/// WebView2 registers its drop targets only for windows visible at creation, and
/// one created hidden keeps a "forbidden" drop cursor for ever.
pub(crate) fn place_windows(app: &AppHandle) {
    let cfg = config::load();
    if let Some(notch) = app.get_webview_window("notch") {
        let _ = position_notch(&notch, &cfg.edge);
        let _ = notch.hide();
    }
    let dock = app.get_webview_window("dock");
    if let Some(dock) = &dock {
        // The page paints the bar on a transparent window, which gives full
        // control of its corners; no Mica or DWM rounding here.
        let _ = position_dock(dock, &cfg.edge);
        let _ = dock.set_always_on_top(cfg.always_on_top);
        let _ = dock.show();
    }
    apply_capture_policy(app, cfg.capture_visible);
    #[cfg(windows)]
    if let Some(dock) = dock {
        accept_links(app, &dock);
        watch::start(app, &dock);
    }
}

/// Take links dropped from a browser, on the dock and on the notch (a link
/// dragged there reveals the dock). WebView2 may create its child windows
/// later, and a missed one keeps WebView2's own target, which discards them:
/// register again once they surely exist.
#[cfg(windows)]
fn accept_links(app: &AppHandle, dock: &WebviewWindow) {
    let register = |host: &WebviewWindow, dock: &WebviewWindow| {
        let (Ok(host_hwnd), Ok(dock_hwnd)) = (host.hwnd(), dock.hwnd()) else {
            return;
        };
        let (host_raw, dock_raw) = (host_hwnd.0 as isize, dock_hwnd.0 as isize);
        let target = dock.clone();
        let _ = host.with_webview(move |_| win::link_drop::install(host_raw, dock_raw, target));
    };
    register(dock, dock);
    let app = app.clone();
    std::thread::spawn(move || {
        for delay in [1500u64, 6000] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            let Some(dock) = app.get_webview_window("dock") else {
                return;
            };
            for label in ["dock", "notch"] {
                if let Some(host) = app.get_webview_window(label) {
                    register(&host, &dock);
                }
            }
        }
    });
}
