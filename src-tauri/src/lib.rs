//! Booki Dock — Tauri backend.
//!
//! Owns the frameless always-on-top dock window, the system-tray icon, config
//! persistence, app launching and (on Windows) native window management.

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
mod page;
mod partners;
mod pin_care;
mod pins_merge;
mod plugin_tools;
mod plugins;
mod profile_store;
mod profiles;
mod programs;
mod quick_actions;
mod readings;
mod recent_files;
mod recovery;
mod reminders;
mod resting;
mod running;
mod sensors;
mod settings_file;
mod settings_window;
mod shortcuts;
#[cfg(windows)]
mod signals;
mod snapshot;
mod startup;
mod surface_geometry;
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
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use app_catalog::*;
use clipboard::*;
use config::Config;
use directory::DirItem;
use dock_window::*;
use favicon::*;
use files::*;
use launch::*;
use look::*;
use media::*;
use metrics::*;
use notch_window::*;
use note_commands::*;
use notifications::notify;
use profiles::*;
use recent_files::*;
use settings_file::*;
use settings_window::*;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tray::*;
use updates::*;
use windows_commands::*;

/// True while hide_all has blacked out dock + notch for a fullscreen app.
/// Reveal / tray / save_config must not resurface Booki until the frontend
/// clears this after fullscreen ends.
static FULLSCREEN_BLACKOUT: AtomicBool = AtomicBool::new(false);

/// Interactive regions of the dock "stage" window, reported by the frontend
/// (window-relative CSS px). The stage is a fixed-size transparent window that
/// never resizes for flyouts/menus; a cursor watcher flips it click-through
/// whenever the cursor isn't over one of these rects. `bool` = the whole
/// window is interactive (edge-move overlay, internal drags).
#[allow(clippy::type_complexity)]
/// Clickable regions a window reported, plus whether the whole window is live.
type HitRegions = Mutex<(Vec<(f64, f64, f64, f64)>, bool)>;
static HIT_RECTS: HitRegions = Mutex::new((Vec::new(), true));

/// Same contract as HIT_RECTS, but for the notch window. The notch OS window is
/// intentionally larger than the painted pill (hover/glow room); without this,
/// transparent padding would block clicks on apps behind it.
#[allow(clippy::type_complexity)]
static NOTCH_HIT_RECTS: HitRegions = Mutex::new((Vec::new(), false));
/// Set when something made a window interactive behind the cursor watcher's
/// back (a reveal). The watcher caches what it last applied, so without this
/// it never made the window click-through again: the dock's tall transparent
/// window then swallowed clicks over half the screen until the pointer
/// crossed the bar.
pub(crate) static CURSOR_RESYNC: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Grows whenever the displays, or the one the dock is on, may have changed.
pub(crate) static DISPLAYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

static DOCK_HOME_RECT: Mutex<(i32, i32, i32, i32)> = Mutex::new((0, 0, 0, 0));

fn apply_capture_policy(app: &AppHandle, visible: bool) {
    #[cfg(windows)]
    {
        for label in ["dock", "notch"] {
            if let Some(window) = app.get_webview_window(label) {
                if let Ok(hwnd) = window.hwnd() {
                    win::set_capture_visible(hwnd.0 as isize, visible);
                }
            }
        }
        win::material::follow_capture();
        bar::set_capture(visible);
    }
    #[cfg(not(windows))]
    {
        let _ = (app, visible);
    }
}

// ─────────────────────────────── Commands ───────────────────────────────

/// Copy plain text to the clipboard (e.g. a file's path from the flyout).
#[tauri::command]
async fn copy_text(text: String) -> bool {
    util::blocking(move || win::set_clipboard_text(&text))
        .await
        .unwrap_or(false)
}

fn apply_always_on_top(app: &AppHandle) {
    let cfg = config::load();
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.set_always_on_top(cfg.always_on_top);
    }
    // The notch remains reachable while the dock is hidden. This does not
    // raise or focus the larger dock window.
    if let Some(notch) = app.get_webview_window("notch") {
        let _ = notch.set_always_on_top(true);
    }
}

/// Set when Windows started Booki at sign-in (the Run entry passes
/// `--autostart`), so the first minute can stay out of the way of
/// everything else that is starting.
static LAUNCHED_AT_LOGIN: AtomicBool = AtomicBool::new(false);

/// Did Windows start this Booki at sign-in? The dock defers its own
/// non-urgent work (update check, catalog scans) when it did.
#[tauri::command]
fn launched_at_login() -> bool {
    LAUNCHED_AT_LOGIN.load(Ordering::Relaxed)
}

/// Claude Code / Codex sessions that are working, waiting or just done,
/// for a notch window that just loaded (changes arrive as events).
#[tauri::command]
fn agent_activity() -> Vec<agent_activity::Activity> {
    agent_activity::current()
}

/// Installed state of an optional plugin (Settings > Plugins).
#[tauri::command]
async fn plugin_status(id: String) -> Result<plugins::Status, String> {
    let plugin = plugins::find(&id).ok_or("unknown plugin")?;
    util::blocking(move || plugins::status(plugin)).await
}

/// Download, verify and install a plugin the person chose in Settings.
#[tauri::command]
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

#[tauri::command]
async fn plugin_uninstall(id: String) -> Result<(), String> {
    let plugin = plugins::find(&id).ok_or("unknown plugin")?;
    util::blocking(move || plugins::uninstall(plugin)).await?
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Hide both windows (full blackout, e.g. while a fullscreen app is running).
#[tauri::command]
fn hide_all(app: AppHandle) {
    FULLSCREEN_BLACKOUT.store(true, Ordering::Relaxed);
    if let Some(notch) = app.get_webview_window("notch") {
        let _ = notch.hide();
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.hide();
    }
    resting::changed();
}

/// Clear the fullscreen blackout latch so reveal/hide can run again. The
/// frontend decides whether to call reveal_dock or hide_dock afterwards.
#[tauri::command]
fn clear_fullscreen_blackout() {
    FULLSCREEN_BLACKOUT.store(false, Ordering::Relaxed);
}

/// Windows "Do not disturb": `None` when it cannot be read.
#[tauri::command]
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

#[tauri::command]
async fn weather_search(city: String) -> Result<Vec<serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || weather::search(&city))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn weather_current(latitude: f64, longitude: f64) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || weather::current(latitude, longitude))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn weather_forecast(latitude: f64, longitude: f64) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || weather::forecast(latitude, longitude))
        .await
        .map_err(|e| e.to_string())?
}

/// Lets the frontend write to the app log file (for diagnosing issues).
#[tauri::command]
fn frontend_log(level: String, message: String) {
    match level.as_str() {
        "error" => log::error!(target: "frontend", "{message}"),
        "warn" => log::warn!(target: "frontend", "{message}"),
        _ => log::info!(target: "frontend", "{message}"),
    }
}

// ─────────────────────────────── Helpers ────────────────────────────────

static REPOSITION_QUEUED: AtomicBool = AtomicBool::new(false);

/// Re-place the dock and notch for the current displays, on the main thread.
/// Requests that arrive while one is queued fold into it (a scale change
/// reaches both windows, and moving them can report another one).
fn reposition_surfaces(app: &AppHandle) {
    DISPLAYS.fetch_add(1, Ordering::Relaxed);
    if REPOSITION_QUEUED.swap(true, Ordering::AcqRel) {
        return;
    }
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        REPOSITION_QUEUED.store(false, Ordering::Release);
        let cfg = config::load();
        if let Some(dock) = handle.get_webview_window("dock") {
            let _ = position_dock(&dock, &cfg.edge);
        }
        if let Some(notch) = handle.get_webview_window("notch") {
            let _ = position_notch(&notch, &cfg.edge);
        }
        #[cfg(windows)]
        bar::place_again();
    });
    if queued.is_err() {
        REPOSITION_QUEUED.store(false, Ordering::Release);
    }
}

// ──────────────────────────────── Entry ─────────────────────────────────

/// Agent status lines and hooks, answered without starting the app.
pub fn agent_cli() -> bool {
    agent_bridge::run_cli() || partners::run_errand()
}

/// Booki's Claude Code status line and each agent's hooks (opt-in).
#[tauri::command]
async fn agent_bridge_status() -> Result<agent_bridge::BridgeStatus, String> {
    util::blocking(agent_bridge::status).await
}

#[tauri::command]
async fn agent_statusline_set(on: bool) -> Result<agent_bridge::BridgeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || agent_bridge::set_statusline(on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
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
            reveal_running_dock(app);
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
                .with_handler(|app, shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        hotkeys::pressed(app, shortcut);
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
        .invoke_handler(tauri::generate_handler![
            capture_session_active,
            launched_at_login,
            device_battery::device_batteries,
            ai_watch::ai_usage,
            agent_activity,
            foreground_place,
            connectivity::wifi_status,
            connectivity::wifi_networks,
            connectivity::bluetooth_state,
            connectivity::bluetooth_set,
            plugin_tools::plugin_open,
            plugin_tools::plugin_download,
            plugin_tools::plugin_cancel_download,
            plugin_tools::app_updates,
            plugin_tools::app_update,
            plugin_tools::rgb_profiles,
            plugin_tools::rgb_apply,
            app_shelf::app_shelf,
            activity::activity_list,
            activity::activity_add,
            activity::activity_undone,
            activity::activity_clear,
            foresight::suggestion,
            foresight::suggestion_dismiss,
            foresight::suggestions_restore,
            foresight::learned,
            assistant::assistant_status,
            assistant::assistant_key,
            assistant::assistant_quota,
            assistant::assistant_models,
            assistant::assistant_sends,
            assistant::assistant_ask,
            connectivity::audio_devices,
            connectivity::audio_connect,
            partners::partner_status,
            partners::blip_send,
            partners::dictate,
            sensors::sensors,
            sensors::sensors_start,
            plugin_status,
            plugin_install,
            plugin_uninstall,
            quiet_update_supported,
            acquire_update_lock,
            release_update_lock,
            prepare_update,
            read_note_draft,
            write_note_draft,
            clear_note_draft,
            get_config,
            save_config,
            launch_app,
            relocate_shortcut,
            icon_cache::app_icon,
            app_identities,
            plugins::plugins_outdated,
            list_windows,
            running::open_apps,
            agent_windows,
            focus_window,
            toggle_window,
            set_dock_frame,
            set_hit_rects,
            set_notch_hit_rects,
            file_thumbnail,
            copy_text,
            open_with,
            dock_cover_workarea,
            sync_context_menu,
            known_folders,
            hide_dock,
            reveal_dock,
            agent_bridge_status,
            agent_statusline_set,
            agent_hooks_set,
            dock_window::notch_handoff,
            bar::bar_engine,
            bar::bar_notice,
            bar::bar_page,
            bar::bar_ask,
            page::page_ready,
            notch_reveal,
            notch_reveal_for_menu,
            notch_screen,
            watch::screen::scene_snapshot,
            notch_toast,
            notch_toast_dismiss,
            notch_notice,
            notch_preview,
            hide_all,
            clear_fullscreen_blackout,
            profile_list,
            profile_save,
            profile_apply,
            profile_delete,
            profile_preview,
            profile_duplicate,
            profile_rename,
            profile_deleted,
            profile_restore,
            volume_info,
            app_volumes,
            app_volume_set,
            volume_set,
            volume_set_state,
            set_dock_edge,
            open_changelog,
            take_pending_changelog,
            open_settings_tab,
            take_pending_tab,
            export_config,
            keeper::backup_file,
            export_diagnostics,
            dnd_state,
            weather_search,
            weather_current,
            weather_forecast,
            import_config,
            preview_config_import,
            paths_exist,
            image_data_uri,
            app_version,
            reset_config,
            open_settings,
            open_location,
            close_window,
            frequent_apps,
            clear_app_usage,
            habits::dock_ideas,
            notch_manners::notch_manner,
            notch_manners::notch_forget,
            hotkeys::apply_hotkeys,
            hotkeys::hotkeys_refused,
            hotkeys::hotkey_check,
            move_paths,
            list_monitors,
            dock_monitor_at_cursor,
            set_material,
            config_recovery_status,
            platform_capabilities,
            desktop_picture,
            settings_backdrop,
            acknowledge_config_recovery,
            start_fresh_config,
            system_stats,
            battery_status,
            app_usage,
            fetch_favicon,
            set_autostart,
            get_autostart,
            trash_paths,
            trash_count,
            empty_trash,
            recent_files_for,
            app_recent_items,
            notify,
            clipboard_history,
            clipboard_storage_failed,
            clipboard_summary,
            clipboard_copy,
            clipboard_copy_image,
            clipboard_image,
            clipboard_delete,
            clipboard_favorite,
            clipboard_private,
            clipboard_clear,
            open_data_dir,
            media_info,
            capture_use::capture_use,
            file_search::search_files,
            quick_actions::quick_action,
            on_screen::follow_readings,
            reminders::reminders_ready,
            file_tray::tray_files,
            file_tray::tray_add,
            file_tray::tray_remove,
            notch_room,
            app_notices::app_notices_access,
            app_notices::app_notice_sources,
            app_notices::app_notice_done,
            app_notices::app_unread,
            media_art,
            media_seek,
            media_toggle,
            media_next,
            media_prev,
            list_dir,
            folder_summary,
            is_dir,
            list_installed_apps,
            sync_native_language,
            display_on,
            attention_windows,
            dismiss_attention,
            quit,
            frontend_log,
        ])
        .on_window_event(|window, event| {
            // An update started from Settings must not stay locked after the
            // Settings window that held the lock is gone.
            if matches!(event, tauri::WindowEvent::Destroyed) && window.label() == "settings" {
                UPDATE_LOCK.store(false, Ordering::SeqCst);
            }
            // A monitor's scale can change (Settings > Display > Scale) with
            // no display change, so the "display" signal never fires; the
            // dock and notch would keep their old physical size and position.
            if let tauri::WindowEvent::ScaleFactorChanged { .. } = event {
                if matches!(window.label(), "dock" | "notch") {
                    reposition_surfaces(window.app_handle());
                }
            }
        })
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
            #[cfg(windows)]
            startup::come_back();
            let name = app.package_info().name.clone();
            std::thread::spawn(move || {
                icon_cache::tidy();
                leftovers::tidy(&name);
            });
            // System tray, in the configured language. The dock corrects it
            // through sync_native_language once it has resolved "system".
            native_text::set_current(native_text::resolve(&config::load().language));
            build_tray(app.handle());
            keeper::start();
            hotkeys::start(app.handle());
            readings::start(app.handle());
            focus::start();
            reminders::start(app.handle());
            app_notices::start(app.handle());
            resting::start(app.handle());
            foresight::start(app.handle());
            pin_care::start(app.handle());
            ai_watch::start(app.handle());
            plugin_tools::watch_updates(app.handle());
            #[cfg(windows)]
            capture_use::start(app.handle());
            auto_profile::start(app.handle());
            running::start(app.handle());
            bar::follow_settings(app.handle());
            habits::start();
            on_screen::start(app.handle());

            startup::place_windows(app.handle());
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
