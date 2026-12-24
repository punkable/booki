//! Booki, a dock for Windows.
//!
//! `bar/` is what is seen: the dock, the notch, what opens beside them and
//! Settings (`bar/prefs/`). `host/` is what a program needs of its system. The
//! rest follows the PC, keeps the settings and does what is asked.

// What Booki is made of is Windows'; elsewhere it is only built to be tested.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

mod activity;
mod agent_activity;
mod agent_bridge;
#[cfg(any(windows, test))]
mod agent_windows;
mod ai_usage;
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
mod capture_use;
mod clipboard;
mod clipboard_images;
mod clipboard_storage;
mod clock;
mod colour;
mod config;
mod config_document;
mod config_transaction;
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
mod habits;
mod host;
mod hotkeys;
mod icon_cache;
mod keeper;
mod launch;
mod leftovers;
mod look;
mod make_room;
mod media;
mod metrics;
mod native_text;
mod notch_manners;
mod notch_window;
mod note_commands;
mod note_journal;
mod notifications;
mod on_screen;
mod opencode;
mod partners;
mod pin_care;
mod pins_merge;
mod plugin_tools;
mod plugins;
mod profile_store;
mod profiles;
mod programs;
mod quick_actions;
mod reach;
mod readings;
mod recent_files;
mod recovery;
mod reminders;
mod running;
mod sensors;
mod settings_file;
mod settings_window;
mod shortcuts;
#[cfg(windows)]
mod signals;
mod snapshot;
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
mod zst;

use host::AppHandle;

use app_catalog::*;
use clipboard::*;
use config::Config;
use directory::DirItem;
use dock_window::*;
use launch::*;
use settings_file::*;
use settings_window::*;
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

/// Claude Code / Codex sessions that are working, waiting or just done,
/// for a notch window that just loaded (changes arrive as events).
fn agent_activity() -> Vec<agent_activity::Activity> {
    agent_activity::current()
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
    bar::place_again();
}

// ──────────────────────────────── Entry ─────────────────────────────────

/// Agent status lines and hooks, answered without starting the app.
pub fn agent_cli() -> bool {
    #[cfg(windows)]
    if win::shortcut::run_cli() {
        return true;
    }
    agent_bridge::run_cli() || partners::run_errand()
}

/// Booki's Claude Code status line and each agent's hooks (opt-in).
async fn agent_bridge_status() -> Result<agent_bridge::BridgeStatus, String> {
    util::blocking(agent_bridge::status).await
}
async fn agent_statusline_set(on: bool) -> Result<agent_bridge::BridgeStatus, String> {
    crate::host::spawn_blocking(move || agent_bridge::set_statusline(on))
        .await
        .map_err(|e| e.to_string())?
}
async fn agent_hooks_set(agent: String, on: bool) -> Result<agent_bridge::BridgeStatus, String> {
    crate::host::spawn_blocking(move || agent_bridge::set_hooks(&agent, on))
        .await
        .map_err(|e| e.to_string())?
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
    begin(&AppHandle);
}

fn begin(app: &AppHandle) {
    log::info!("Booki backend started");
    dock_window::start_monitor_follow(*app);
    {
        let handle = *app;
        agent_activity::start(config::watch_agent_activity, move |activity| {
            let _ = handle.emit(agent_activity::EVENT, activity);
        });
    }
    #[cfg(windows)]
    signals::start(app);
    clipboard::start(app);
    // Cold start from the Explorer context menu ("Add to Booki" while
    // Booki wasn't running): apply the pin args of THIS process before
    // the dock is drawn, so the item is already on it.
    {
        let argv: Vec<String> = std::env::args().collect();
        let _ = handle_pin_argv(app, &argv);
    }
    startup::repair_autostart();
    std::thread::spawn(move || {
        icon_cache::tidy();
        leftovers::tidy(host::NAME);
        leftovers::no_browser();
    });
    native_text::set_current(native_text::resolve(&config::load().language));
    keeper::start();
    hotkeys::start();
    readings::start(app);
    focus::start();
    reminders::start(app);
    app_notices::start(app);
    foresight::start(app);
    pin_care::start(app);
    ai_watch::start(app);
    plugin_tools::watch_updates(app);
    #[cfg(windows)]
    capture_use::start(app);
    auto_profile::start(app);
    running::start(app);
    bar::begin(app);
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
    on_screen::start(app);

    #[cfg(windows)]
    {
        watch::start(app);
        win::platform::come_back();
    }
}
