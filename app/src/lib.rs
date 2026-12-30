//! Booki, a dock for Windows.
//!
//! `bar/` is what is seen: the dock, the notch, what opens beside them and
//! Settings (`bar/prefs/`). `host/` is what a program needs of its system. The
//! rest follows the PC, keeps the settings and does what is asked.

// What Booki is made of is Windows'; elsewhere it is only built to be tested.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

mod activity;
mod ai_watch;
mod airpods;
mod app_catalog;
mod app_notices;
mod app_shelf;
#[cfg(any(windows, test))]
mod approach;
mod apps;
mod assistant;
mod auto_profile;
mod bar;
mod beats;
mod brain;
mod capture_use;
mod carry;
mod clipboard;
mod clipboard_images;
mod clipboard_storage;
mod clock;
mod codes;
mod colour;
mod config;
mod config_document;
mod connectivity;
mod device_battery;
mod directory;
mod dnd;
mod dock_window;
mod favicon;
mod file_search;
mod file_tray;
mod files;
mod focus;
mod foresight;
mod games;
mod gestures;
mod habits;
mod history;
mod host;
mod hotkeys;
mod icon_cache;
mod keeper;
mod kin;
mod launch;
mod leftovers;
mod look;
mod make_room;
mod media;
mod media_update;
mod metrics;
mod native_text;
mod notch_manners;
mod notch_window;
mod note_commands;
mod note_journal;
mod notifications;
mod on_screen;
mod opencode;
mod other_tools;
mod partners;
mod pin_care;
mod plugin_tools;
mod plugins;
mod profile_store;
mod profiles;
mod programs;
mod pulse;
#[cfg(windows)]
mod pulse_install;
mod quick_actions;
mod reach;
mod readings;
mod recent_files;
mod recovery;
mod reminders;
mod rhythms;
mod rules;
mod running;
mod sealed;
mod sensors;
mod settings_file;
mod shortcuts;
#[cfg(windows)]
mod signals;
mod snapshot;
#[cfg_attr(not(windows), allow(dead_code))]
mod sorts;
mod startup;
mod update_backup;
mod updates;
mod usage;
mod util;
mod wallpaper;
mod watch;
mod weather;
mod win;
mod windows_commands;

use app_catalog::*;
use clipboard::*;
use config::Config;
use directory::DirItem;
use dock_window::*;
use launch::*;
use settings_file::*;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// True while hide_all has blacked out dock + notch for a fullscreen app.
/// Nothing brings Booki back until the full screen ends.
static FULLSCREEN_BLACKOUT: AtomicBool = AtomicBool::new(false);

/// Grows whenever the displays, or the one the dock is on, may have changed.
pub(crate) static DISPLAYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static DOCK_HOME_RECT: Mutex<(i32, i32, i32, i32)> = Mutex::new((0, 0, 0, 0));

fn apply_capture_policy(visible: bool) {
    #[cfg(windows)]
    bar::set_capture(visible);
    #[cfg(not(windows))]
    let _ = visible;
}

// ─────────────────────────────── Commands ───────────────────────────────

/// Set when Windows started Booki at sign-in (the Run entry passes
/// `--autostart`), so the first minute can stay out of the way of
/// everything else that is starting.
static LAUNCHED_AT_LOGIN: AtomicBool = AtomicBool::new(false);

/// Did Windows start this Booki at sign-in? The dock defers its own
/// non-urgent work (update check, catalog scans) when it did.
fn launched_at_login() -> bool {
    LAUNCHED_AT_LOGIN.load(Ordering::Relaxed)
}

/// Download, verify and install a plugin the person chose in Settings.
async fn plugin_install(id: String) -> Result<String, String> {
    let plugin = plugins::find(&id).ok_or("unknown plugin")?;
    // Nothing third-party is fetched before the person accepts the terms.
    if config::load().plugin_terms < plugins::TERMS_VERSION {
        return Err("accept the plugin terms first".into());
    }
    crate::host::spawn_blocking(move || plugins::install(plugin))
        .await
        .map_err(|e| e.to_string())?
}
async fn plugin_uninstall(id: String) -> Result<(), String> {
    let plugin = plugins::find(&id).ok_or("unknown plugin")?;
    util::blocking(move || plugins::uninstall(plugin)).await?
}
/// Windows "Do not disturb": `None` when it cannot be read.
async fn dnd_state() -> Option<bool> {
    let on = crate::host::spawn_blocking(dnd::state).await.ok().flatten();
    // Whoever hears that it is on has to hear when it ends, however short.
    if on == Some(true) {
        readings::refresh(readings::Reading::Dnd);
    }
    on
}
// ─────────────────────────────── Helpers ────────────────────────────────

/// The displays, or their scale, may be others now.
#[cfg(windows)]
fn reposition_surfaces() {
    DISPLAYS.fetch_add(1, Ordering::Relaxed);
    bar::look_again();
}

// ──────────────────────────────── Entry ─────────────────────────────────

/// Agent status lines and hooks, answered without starting the app.
pub fn agent_cli() -> bool {
    #[cfg(windows)]
    if win::shortcut::run_cli() {
        return true;
    }
    other_tools::run_cli() || partners::run_errand()
}

pub fn run() {
    startup::install_panic_hook();
    // If Booki is already running, a new launch (its icon pressed while the
    // autostart copy is alive, or "Add to Booki" in Explorer) tells the other
    // one what it was opened with, and ends: there are never two docks.
    #[cfg(windows)]
    if !host::only_one() {
        return;
    }
    host::begin_diary();
    if std::env::args().any(|arg| arg == "--autostart") {
        LAUNCHED_AT_LOGIN.store(true, Ordering::Relaxed);
        #[cfg(windows)]
        startup::step_back_at_sign_in();
    }
    // Before any window exists: taskbar grouping and toasts follow this ID,
    // which the installers also stamp on the Start-menu shortcut. The logger
    // is not up yet; a failure shows up later as a `notify` error.
    #[cfg(windows)]
    let _ = win::set_app_user_model_id(notifications::APP_USER_MODEL_ID);
    #[cfg(windows)]
    host::run(begin);
    #[cfg(not(windows))]
    begin();
}

fn begin() {
    #[cfg(windows)]
    log::info!(
        "Booki backend started, {} ms after it was opened",
        win::platform::open_for().as_millis()
    );
    dock_window::start_monitor_follow();
    opencode::start();
    other_tools::once();
    media_update::retire::start();
    #[cfg(windows)]
    signals::start();
    clipboard::start();
    // Cold start from the Explorer context menu ("Add to Booki" while
    // Booki wasn't running): apply the pin args of THIS process before
    // the dock is drawn, so the item is already on it.
    {
        let argv: Vec<String> = std::env::args().collect();
        let _ = handle_pin_argv(&argv);
    }
    startup::repair_autostart();
    std::thread::spawn(move || {
        sealed::seal_all();
        icon_cache::tidy();
        leftovers::tidy(host::NAME);
        leftovers::no_browser();
    });
    native_text::set_current(native_text::resolve(&config::load().language));
    keeper::start();
    hotkeys::start();
    readings::start();
    focus::start();
    reminders::start();
    app_notices::start();
    foresight::start();
    pin_care::start();
    ai_watch::start();
    plugin_tools::watch_updates();
    #[cfg(windows)]
    capture_use::start();
    auto_profile::start();
    rules::start();
    history::start();
    running::start();
    bar::begin();
    // The program busy for a while: what is drawn goes on all the same
    // (scripts/prefs-windows.ps1).
    #[cfg(debug_assertions)]
    if let Some(time) = std::env::var("BOOKI_SLOW")
        .ok()
        .and_then(|one| one.parse().ok())
    {
        std::thread::sleep(std::time::Duration::from_secs(time));
    }
    habits::start();
    on_screen::start();

    #[cfg(windows)]
    {
        watch::start();
        win::platform::come_back();
    }
}
