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
