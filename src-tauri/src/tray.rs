//! Booki's icon beside the clock and its menu.
use super::*;
pub(crate) fn quit(app: AppHandle) {
    log::info!("Booki was closed from its Settings");
    app.exit(0);
}

/// The tray icon. At sign-in Explorer may not have a notification area yet and
/// Windows refuses the icon; Booki runs without it and keeps trying for a
/// while instead of not starting at all.
pub(crate) fn build_tray(app: &AppHandle) {
    fn attempt(app: &AppHandle) -> tauri::Result<()> {
        let menu = tray_menu(app, native_text::current())?;
        let mut tray = TrayIconBuilder::with_id("booki-tray")
            .tooltip(env!("BOOKI_RUN"))
            .menu(&menu)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "toggle" => toggle_dock(),
                "settings" => open_settings_window(),
                "quit" => {
                    log::info!("Booki was closed from the notification area");
                    app.exit(0);
                }
                _ => {}
            })
            .on_tray_icon_event(|_tray, event| match event {
                // Left click toggles the dock; double click opens settings.
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => toggle_dock(),
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => open_settings_window(),
                _ => {}
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app).map(|_| ())
    }
    let Err(error) = attempt(app) else { return };
    log::warn!("Tray icon refused, retrying: {error}");
    let app = app.clone();
    std::thread::spawn(move || {
        for wait in [2, 5, 10, 20, 40, 60] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            let (tx, rx) = std::sync::mpsc::channel();
            let handle = app.clone();
            let asked = app.run_on_main_thread(move || {
                let _ = tx.send(attempt(&handle).is_ok());
            });
            if asked.is_err() || rx.recv().unwrap_or(true) {
                return;
            }
        }
    });
}

/// The tray's right-click menu in one language.
pub(crate) fn tray_menu(app: &AppHandle, language: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let text = native_text::text(language);
    let toggle = MenuItem::with_id(app, "toggle", text.toggle, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", text.settings, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", text.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&toggle, &settings, &quit_item])
}

/// The language of the settings, from now on: the tray too.
pub(crate) fn follow_language(app: &AppHandle) {
    let language = native_text::resolve(&config::snapshot().language);
    if !native_text::set_current(language) {
        return;
    }
    if let Some(tray) = app.tray_by_id("booki-tray") {
        match tray_menu(app, language) {
            Ok(menu) => drop(tray.set_menu(Some(menu))),
            Err(error) => log::warn!("Tray menu not rebuilt: {error}"),
        }
    }
}
