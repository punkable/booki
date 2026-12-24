//! Booki Dock — Tauri backend.
//!
//! Owns the frameless always-on-top dock window, the system-tray icon, config
//! persistence, app launching and (on Windows) native window management.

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
mod tray;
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

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, PhysicalPosition, PhysicalSize};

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
use tray::*;

/// True while hide_all has blacked out dock + notch for a fullscreen app.
/// Reveal / tray / save_config must not resurface Booki until the frontend
/// clears this after fullscreen ends.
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
    tauri::async_runtime::spawn_blocking(move || plugins::install(plugin))
        .await
        .map_err(|e| e.to_string())?
}
async fn plugin_uninstall(id: String) -> Result<(), String> {
    let plugin = plugins::find(&id).ok_or("unknown plugin")?;
    util::blocking(move || plugins::uninstall(plugin)).await?
}
/// Windows "Do not disturb": `None` when it cannot be read.
async fn dnd_state() -> Option<bool> {
    let on = tauri::async_runtime::spawn_blocking(dnd::state)
        .await
        .ok()
        .flatten();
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
    agent_bridge::run_cli() || partners::run_errand()
}

/// Booki's Claude Code status line and each agent's hooks (opt-in).
async fn agent_bridge_status() -> Result<agent_bridge::BridgeStatus, String> {
    util::blocking(agent_bridge::status).await
}
async fn agent_statusline_set(on: bool) -> Result<agent_bridge::BridgeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || agent_bridge::set_statusline(on))
        .await
        .map_err(|e| e.to_string())?
}
async fn agent_hooks_set(agent: String, on: bool) -> Result<agent_bridge::BridgeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || agent_bridge::set_hooks(&agent, on))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    startup::install_panic_hook();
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
    tauri::Builder::default()
        // MUST be the first plugin: if Booki is already running, a new launch
        // (e.g. clicking the icon while the autostart copy is alive) just brings
        // the existing dock to the front and exits, instead of duplicating
        // everything. Windows startup then never ends up with two docks.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // A context-menu "Add to Booki" click launches a second instance
            // with --pin args: apply them here, then surface the dock so the
            // user SEES the item land on the bar.
            let _ = handle_pin_argv(app, &argv);
            reveal_running_dock();
        }))
        .plugin(tauri_plugin_drag::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                // Cap the log so it can never grow without bound; keep just the
                // most recent file. Sustainable for a long-running background app.
                .max_file_size(1_000_000) // ~1 MB
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|_, shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        hotkeys::pressed(shortcut);
                    }
                })
                .build(),
        )
        .plugin({
            let updater = tauri_plugin_updater::Builder::new();
            #[cfg(windows)]
            let updater = match std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
            {
                Some(directory) => {
                    // NSIS requires /D to be the final argument, without quotes.
                    // Pin the update to this executable's directory, including custom paths.
                    let mut argument = std::ffi::OsString::from("/D=");
                    argument.push(directory.as_os_str());
                    updater.installer_arg(argument)
                }
                None => updater,
            };
            updater.build()
        })
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            log::info!("Booki backend started");
            dock_window::start_monitor_follow(app.handle().clone());
            {
                let handle = app.handle().clone();
                agent_activity::start(config::watch_agent_activity, move |activity| {
                    let _ = handle.emit(agent_activity::EVENT, activity);
                });
            }
            #[cfg(windows)]
            signals::start(app.handle());
            clipboard::start(app.handle());
            // Cold start from the Explorer context menu ("Add to Booki" while
            // Booki wasn't running): apply the pin args of THIS process before
            // the dock loads, so the item is already on the bar at first paint.
            {
                let argv: Vec<String> = std::env::args().collect();
                let _ = handle_pin_argv(app.handle(), &argv);
            }
            startup::repair_autostart();
            let name = app.package_info().name.clone();
            std::thread::spawn(move || {
                icon_cache::tidy();
                leftovers::tidy(&name);
            });
            // System tray, in the configured language.
            native_text::set_current(native_text::resolve(&config::load().language));
            build_tray(app.handle());
            keeper::start();
            hotkeys::start(app.handle());
            readings::start(app.handle());
            focus::start();
            reminders::start(app.handle());
            app_notices::start(app.handle());
            foresight::start(app.handle());
            pin_care::start(app.handle());
            ai_watch::start(app.handle());
            plugin_tools::watch_updates(app.handle());
            #[cfg(windows)]
            capture_use::start(app.handle());
            auto_profile::start(app.handle());
            running::start(app.handle());
            bar::begin(app.handle());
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
            on_screen::start(app.handle());

            #[cfg(windows)]
            watch::start(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running Booki dock")
        .run(|_app, event| {
            // With Rust drawing the dock there may be no page, and Booki is
            // still there. Quitting on purpose brings a code.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = &event
            {
                api.prevent_exit();
            }
            // Never leave Do not disturb on after Booki is gone.
            if let tauri::RunEvent::Exit = event {
                log::info!("Booki ends");
                dnd::restore();
                bar::guard::lasted();
            }
        });
}
