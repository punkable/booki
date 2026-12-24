//! The dock window: monitor choice, placement on an edge, hiding and revealing.

use super::*;
use crate::bar::{self, Call};

/// Painted bar size (physical px) from the last full set_dock_frame, so
/// position_dock can re-anchor the occlusion rect without the flyout room.
static DOCK_HOME_SIZE: Mutex<(i32, i32)> = Mutex::new((0, 0));

/// Resolve in native physical coordinates: JS screenX is ambiguous across DPI.
#[tauri::command]
pub(crate) fn dock_monitor_at_cursor(window: WebviewWindow) -> Option<serde_json::Value> {
    let point = window.cursor_position().ok()?;
    list_monitors(window)
        .into_iter()
        .find(|monitor| {
            point.x >= monitor.x as f64
                && point.y >= monitor.y as f64
                && point.x < monitor.x as f64 + monitor.w as f64
                && point.y < monitor.y as f64 + monitor.h as f64
        })
        .map(|monitor| serde_json::json!({ "index": monitor.index, "name": monitor.name }))
}

#[derive(serde::Serialize)]
pub(crate) struct MonitorInfo {
    pub(crate) index: i32,
    pub(crate) name: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) primary: bool,
}

/// List the available monitors so the user can choose where the dock lives.
#[tauri::command]
pub(crate) fn list_monitors(window: WebviewWindow) -> Vec<MonitorInfo> {
    let primary = window
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    window
        .available_monitors()
        .map(|ms| {
            ms.iter()
                .enumerate()
                .map(|(i, m)| MonitorInfo {
                    index: i as i32,
                    name: m
                        .name()
                        .cloned()
                        .unwrap_or_else(|| format!("Monitor {}", i + 1)),
                    x: m.position().x,
                    y: m.position().y,
                    w: m.size().width,
                    h: m.size().height,
                    primary: m.name().cloned() == primary,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `monitor: -2` means "follow the pointer": the dock lives on the display
/// the pointer settled on last, chosen by `start_monitor_follow`.
pub(crate) const FOLLOW_POINTER: i32 = -2;
static FOLLOWED: Mutex<String> = Mutex::new(String::new());

#[cfg(windows)]
fn monitor_name_at_cursor(_: &AppHandle) -> Option<String> {
    win::monitor_at_cursor()
}

#[cfg(not(windows))]
fn monitor_name_at_cursor(app: &AppHandle) -> Option<String> {
    let point = app.cursor_position().ok()?;
    app.available_monitors().ok()?.into_iter().find_map(|m| {
        let (p, z) = (m.position(), m.size());
        let inside = point.x >= p.x as f64
            && point.y >= p.y as f64
            && point.x < p.x as f64 + z.width as f64
            && point.y < p.y as f64 + z.height as f64;
        inside.then(|| m.name().cloned().unwrap_or_default())
    })
}

/// With "follow the pointer", move the dock once the pointer has rested on
/// another display for a moment, so crossing a screen on the way somewhere
/// does not drag the dock along.
pub(crate) fn start_monitor_follow(app: AppHandle) {
    std::thread::spawn(move || {
        let mut candidate = String::new();
        let mut since = std::time::Instant::now();
        loop {
            // Most people never turn this on: look for the setting, not the pointer.
            let following = config::selected_monitor() == FOLLOW_POINTER;
            std::thread::sleep(std::time::Duration::from_millis(if following {
                350
            } else {
                3000
            }));
            if !following {
                candidate.clear();
                continue;
            }
            let Some(name) = monitor_name_at_cursor(&app) else {
                continue;
            };
            if *FOLLOWED.lock().unwrap() == name {
                candidate.clear();
                continue;
            }
            if candidate != name {
                candidate = name;
                since = std::time::Instant::now();
                continue;
            }
            if since.elapsed() < std::time::Duration::from_millis(900) {
                continue;
            }
            let cfg = config::load();
            if cfg.monitor != FOLLOW_POINTER {
                candidate.clear();
                continue;
            }
            *FOLLOWED.lock().unwrap() = candidate.clone();
            crate::DISPLAYS.fetch_add(1, Ordering::Relaxed);
            if let Some(dock) = app.get_webview_window("dock") {
                let _ = position_dock(&dock, &cfg.edge);
            }
            let _ = app.emit("booki://dock-monitor-changed", candidate.clone());
            #[cfg(windows)]
            crate::look::settings_moved(&app); // that screen has its own picture
        }
    });
}

/// A screen, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Display {
    pub name: String,
    pub at: [i32; 2],
    pub size: [u32; 2],
    pub scale: f64,
    pub primary: bool,
}
impl Display {
    pub(crate) fn position(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.at[0], self.at[1])
    }
    pub(crate) fn size(&self) -> PhysicalSize<u32> {
        PhysicalSize::new(self.size[0], self.size[1])
    }
    pub(crate) fn scale_factor(&self) -> f64 {
        self.scale
    }
}

/// All of them. On Windows it waits for no other thread.
pub(crate) fn displays(app: &AppHandle) -> Vec<Display> {
    #[cfg(windows)]
    {
        let _ = app;
        win::displays::displays()
    }
    #[cfg(not(windows))]
    {
        let name = |one: &tauri::Monitor| one.name().cloned().unwrap_or_default();
        let first = app.primary_monitor().ok().flatten();
        let first = first.map(|one| name(&one));
        let all = app.available_monitors().unwrap_or_default().into_iter();
        all.map(|one| Display {
            at: [one.position().x, one.position().y],
            size: [one.size().width, one.size().height],
            scale: one.scale_factor(),
            primary: first.as_ref() == Some(&name(&one)),
            name: name(&one),
        })
        .collect()
    }
}

/// Prefer the stable display name. Keep the preference while disconnected.
pub(crate) fn pick_monitor(app: &AppHandle) -> Option<Display> {
    let cfg = config::load();
    let followed = FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    choose(displays(app), &cfg, &followed)
}
fn choose(all: Vec<Display>, cfg: &config::Config, followed: &str) -> Option<Display> {
    let named = |name: &str| all.iter().find(|one| one.name == name).cloned();
    let primary = || {
        let primary = all.iter().find(|one| one.primary);
        primary.or(all.first()).cloned()
    };
    if cfg.monitor == FOLLOW_POINTER {
        if let Some(display) = named(followed) {
            return Some(display);
        }
    }
    if !cfg.monitor_name.is_empty() {
        return named(&cfg.monitor_name).or_else(primary);
    }
    let numbered = usize::try_from(cfg.monitor).ok();
    let numbered = numbered.and_then(|at| all.get(at).cloned());
    numbered.or_else(primary)
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn the_screen_that_was_chosen_or_the_first_one() {
        let one = |name: &str, primary| Display {
            name: name.into(),
            at: [0, 0],
            size: [100, 100],
            scale: 1.0,
            primary,
        };
        let all = || vec![one("a", false), one("b", true), one("c", false)];
        let pick = |monitor: i32, name: &str, followed: &str| {
            let cfg = config::Config {
                monitor,
                monitor_name: name.into(),
                ..Default::default()
            };
            choose(all(), &cfg, followed).unwrap().name
        };
        assert_eq!(pick(-1, "", ""), "b");
        assert_eq!(pick(2, "", ""), "c");
        assert_eq!(pick(9, "", ""), "b", "it was unplugged");
        assert_eq!(pick(0, "c", ""), "c");
        assert_eq!(pick(0, "gone", ""), "b");
        assert_eq!(pick(FOLLOW_POINTER, "", "a"), "a");
        assert_eq!(pick(FOLLOW_POINTER, "", "gone"), "b");
        assert!(choose(Vec::new(), &config::Config::default(), "").is_none());
    }
}

/// The dock's window, to ask Windows about its screen: the bar's, or the
/// page's.
#[cfg(windows)]
pub(crate) fn anchor() -> isize {
    match bar::window() {
        0 => crate::page::window("dock"),
        bar => bar,
    }
}

/// Anchor a window to a screen edge of the chosen monitor.
/// Where a dock window of `ww`×`wh` px should sit for `edge` — shared by
/// position_dock (reposition only) and set_dock_frame (atomic resize+move).
pub(crate) fn dock_xy(app: &AppHandle, edge: &str, ww: i32, wh: i32) -> Result<(i32, i32), String> {
    let monitor = pick_monitor(app).ok_or_else(|| "no monitor found".to_string())?;
    let mpos = monitor.position();
    let msize = monitor.size();

    // Use the monitor's WORK AREA (excludes the taskbar — including a
    // temporarily revealed auto-hide bar when taskbar_follow is on) so the dock
    // never sits on top of it. Falls back to the full monitor off-Windows.
    let cfg = config::load();
    let (ax, ay, aw, ah) = win::work_area_ex(
        mpos.x + msize.width as i32 / 2,
        mpos.y + msize.height as i32 / 2,
        cfg.taskbar_follow,
    )
    .unwrap_or((mpos.x, mpos.y, msize.width as i32, msize.height as i32));

    // edge_gap = visual distance from the screen edge to the OUTERMOST Booki
    // chrome (CSS px). 0 = as flush as the stage pad allows.
    // When the notch stays painted with the dock, keep that outer gap for the
    // notch and push the dock inward by the notch's painted depth + air — so
    // they stack (edge → notch → dock) instead of colliding. The slider still
    // goes to 0; clearance is additive, not a silent floor replacing the value.
    // The target monitor's scale, not the one the window is leaving.
    let dpr = monitor.scale_factor();
    let gap = cfg.edge_gap.min(96);
    let margin: i32 =
        ((gap.saturating_sub(18) as f64) * dpr).round() as i32 + crate::make_room::dock_step();

    // Align the dock with the notch's along-edge slot so the two stay parallel:
    // if the notch sits at the top-left, the dock reveals at the left too (not
    // stuck in the center). Only meaningful when the dock is narrower than the
    // span; a full-width dock simply clamps to filling it.
    let slot = cfg.notch_position.as_str();
    Ok(match edge {
        "top" => (along_offset(ax, aw, ww, slot), ay + margin),
        "left" => (ax + margin, along_offset(ay, ah, wh, slot)),
        "right" => (ax + aw - ww - margin, along_offset(ay, ah, wh, slot)),
        // default: bottom
        _ => (along_offset(ax, aw, ww, slot), ay + ah - wh - margin),
    })
}

/// How big it is. On Windows without waiting for the thread it belongs to.
fn size_of_window(window: &WebviewWindow) -> Option<PhysicalSize<u32>> {
    #[cfg(windows)]
    if crate::page::window(window.label()) != 0 {
        let rect = win::window_rect(crate::page::window(window.label()))?;
        let side = |from: i32, to: i32| (to - from).max(0) as u32;
        return Some(PhysicalSize::new(
            side(rect.0, rect.2),
            side(rect.1, rect.3),
        ));
    }
    window.outer_size().ok()
}

pub(crate) fn position_dock(window: &WebviewWindow, edge: &str) -> Result<(), String> {
    let wsize = size_of_window(window).ok_or("the window is not there")?;
    let (x, y) = dock_xy(
        window.app_handle(),
        edge,
        wsize.width as i32,
        wsize.height as i32,
    )?;
    // The occlusion rect is the painted bar that set_dock_frame recorded, not
    // this whole window (flyout room, or the tucked strip). Re-anchor it here.
    let (hw, hh) = *DOCK_HOME_SIZE.lock().unwrap();
    let (hw, hh) = if hw > 0 && hh > 0 {
        (hw, hh)
    } else {
        (wsize.width as i32, wsize.height as i32)
    };
    // The bar that Rust draws says itself where it is.
    if !bar::here() {
        let (hx, hy) = dock_xy(window.app_handle(), edge, hw, hh).unwrap_or((x, y));
        *DOCK_HOME_RECT.lock().unwrap() = (hx, hy, hx + hw, hy + hh);
    }
    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

/// Frame commands size and move the window that calls them, so only the dock may.
fn require_dock(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "dock" {
        Ok(())
    } else {
        Err(format!("{} cannot move the dock frame", window.label()))
    }
}

/// Resize the dock window to fit its content (plus magnify headroom) and
/// re-anchor it to the given edge. Called by the frontend after layout.
///
/// `hidden` tells us whether this frame is the small "notch" (auto-hidden) or
/// the full dock. We only record the full-size geometry as the occlusion
/// watcher's home rect, so smart-hide never measures the shrunken notch.
#[tauri::command]
pub(crate) fn set_dock_frame(
    window: WebviewWindow,
    edge: String,
    width: u32,
    height: u32,
    hidden: Option<bool>,
    home_width: Option<u32>,
    home_height: Option<u32>,
) -> Result<(), String> {
    require_dock(&window)?;
    // Floor at a few px so the thin auto-hide reveal strip is preserved.
    let w = width.max(8);
    let h = height.max(8);
    let (x, y) = dock_xy(window.app_handle(), &edge, w as i32, h as i32)?;
    if hidden != Some(true) && !bar::here() {
        // Occlusion uses the painted bar rect when provided — not the tall
        // stage that includes flyout PANEL_ROOM (that made smart-hide fire for
        // windows that never touched the visible dock).
        let hw = home_width.unwrap_or(w).max(8);
        let hh = home_height.unwrap_or(h).max(8);
        let (hx, hy) = dock_xy(window.app_handle(), &edge, hw as i32, hh as i32).unwrap_or((x, y));
        *DOCK_HOME_RECT.lock().unwrap() = (hx, hy, hx + hw as i32, hy + hh as i32);
        *DOCK_HOME_SIZE.lock().unwrap() = (hw as i32, hh as i32);
    }
    // Resize + reposition in ONE SetWindowPos: the old set_size-then-set_position
    // pair painted an intermediate frame (resized but not yet moved), which read
    // as a blink every time a menu/group flyout grew or shrank the window.
    #[cfg(windows)]
    {
        if let Ok(hwnd) = window.hwnd() {
            win::move_window(hwnd.0 as isize, x, y, w as i32, h as i32);
            let _ = hidden;
            return Ok(());
        }
    }
    window
        .set_size(PhysicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    let _ = hidden;
    Ok(())
}

/// Grow the dock window to cover the whole work area so it can host the
/// edge-move overlay (the 4 anchor targets + ghost preview shown while the
/// user drags the bar to another edge). Returns the CSS size of the work area
/// so the frontend can lay the overlay out in logical pixels. Restored by the
/// usual applyFrame() path when the drag ends.
#[tauri::command]
pub(crate) fn dock_cover_workarea(window: WebviewWindow) -> Result<(f64, f64), String> {
    require_dock(&window)?;
    let monitor =
        pick_monitor(window.app_handle()).ok_or_else(|| "no monitor found".to_string())?;
    let mpos = monitor.position();
    let msize = monitor.size();
    let dpr = monitor.scale_factor();
    let (ax, ay, aw, ah) = win::work_area(
        mpos.x + msize.width as i32 / 2,
        mpos.y + msize.height as i32 / 2,
    )
    .unwrap_or((mpos.x, mpos.y, msize.width as i32, msize.height as i32));
    window
        .set_size(PhysicalSize::new(aw.max(8) as u32, ah.max(8) as u32))
        .map_err(|e| e.to_string())?;
    window
        .set_position(PhysicalPosition::new(ax, ay))
        .map_err(|e| e.to_string())?;
    Ok((aw as f64 / dpr, ah as f64 / dpr))
}

/// The frontend reports which regions of the stage window are actually
/// interactive (the bar with its halo, an open flyout/menu/popover). The
/// cursor watcher consumes this to toggle click-through, so the big
/// transparent window never blocks clicks meant for the apps behind it.
#[tauri::command]
pub(crate) fn set_hit_rects(rects: Vec<(f64, f64, f64, f64)>, all: bool) {
    *HIT_RECTS.lock().unwrap() = (rects, all);
}

/// Hide the dock into the notch: show the small always-on, click-reliable notch
/// window and hide the (full-size) dock window. No resizing of the dock window,
/// so there's no WebView2 repaint race or erratic shrink.
#[tauri::command]
pub(crate) fn hide_dock(app: AppHandle, edge: String) {
    if FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) || crate::bar::here() {
        return;
    }
    show_notch(&app, &edge);
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.hide();
    }
    crate::resting::changed();
}

/// Whether the dock is on the screen, whoever draws it.
pub(crate) fn is_out(app: &AppHandle) -> bool {
    if bar::here() {
        return bar::out();
    }
    #[cfg(windows)]
    {
        // Asked straight to Windows: the thread of the windows may be busy.
        let _ = app;
        win::window_visible(crate::page::window("dock"))
    }
    #[cfg(not(windows))]
    app.get_webview_window("dock")
        .is_some_and(|dock| dock.is_visible().unwrap_or(false))
}

/// The notch takes the place of a dock that tucked itself away.
pub(crate) fn show_notch(app: &AppHandle, edge: &str) {
    if bar::here() {
        return; // it shows its own
    }
    if let Some(notch) = app.get_webview_window("notch") {
        // Re-assert topmost every time the notch surfaces so it never slides
        // behind a swarm of newly-opened windows.
        let _ = notch.set_always_on_top(true);
        let _ = position_notch(&notch, edge);
        let _ = notch.show();
    }
    crate::resting::changed();
}

/// Bring the dock back: hide the notch window (unless notch_always_visible is on)
/// and show the dock window. Used for hover / automatic reveals that must NOT
/// steal keyboard focus. Emits `booki://soft-reveal` so the frontend can clear
/// its hidden state without pinning the dock open (unlike notch click).
#[tauri::command]
pub(crate) fn reveal_dock(app: AppHandle) {
    if FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) || bar::call(Call::Beckon { pushed: false }) {
        return;
    }
    let cfg = config::load();
    if let Some(dock) = app.get_webview_window("dock") {
        // Automatic/hover reveals must not steal keyboard focus from the app
        // the user is working in. A direct notch click uses notch_reveal below.
        let _ = position_dock(&dock, &cfg.edge);
        let _ = dock.set_ignore_cursor_events(false);
        crate::CURSOR_RESYNC.store(true, Ordering::Release);
        let _ = dock.set_always_on_top(cfg.always_on_top);
        let _ = dock.show();
    }
    crate::resting::changed();
    schedule_notch_handoff(&app);
    let _ = app.emit("booki://soft-reveal", ());
}

pub(crate) fn lift_dock_window(dock: &tauri::WebviewWindow) {
    let cfg = config::load();
    if cfg.always_on_top {
        let _ = dock.set_always_on_top(true);
        #[cfg(windows)]
        if let Ok(h) = dock.hwnd() {
            win::raise_topmost(h.0 as isize);
        }
    } else {
        let _ = dock.set_always_on_top(false);
    }
    let _ = dock.show();
    let _ = dock.set_focus();
    crate::resting::changed();
}

/// The notch leaves once the dock has painted its first frame of the reveal
/// (the dock calls `notch_handoff`). Hiding it as soon as the dock window was
/// shown left both on screen for a moment, since the dock paints a few frames
/// later; hiding it first left neither. A fallback hides it regardless.
static HANDOFF: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(crate) fn schedule_notch_handoff(app: &AppHandle) {
    let generation = HANDOFF.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if HANDOFF.load(Ordering::SeqCst) == generation {
            if let Some(notch) = app.get_webview_window("notch") {
                let _ = notch.hide();
            }
            crate::resting::changed();
        }
    });
}

/// The dock has drawn its reveal over the notch: the notch can go now.
#[tauri::command]
pub(crate) fn notch_handoff(app: AppHandle) {
    if bar::here() {
        return;
    }
    HANDOFF.fetch_add(1, Ordering::SeqCst);
    let dock_up = app
        .get_webview_window("dock")
        .and_then(|d| d.is_visible().ok())
        .unwrap_or(false);
    if dock_up {
        if let Some(notch) = app.get_webview_window("notch") {
            let _ = notch.hide();
        }
        crate::resting::changed();
    }
}

/// Bring the already-running Booki's dock to the front (used when a second
/// instance is launched). Shows + focuses the dock window, hides the notch
/// (unless notch_always_visible is on), and tells the frontend to un-hide and
/// pin itself open.
pub(crate) fn reveal_running_dock(app: &AppHandle) {
    if bar::call(Call::Summon { keyboard: true }) {
        return;
    }
    let cfg = config::load();
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = position_dock(&dock, &cfg.edge);
        let _ = dock.set_ignore_cursor_events(false);
        crate::CURSOR_RESYNC.store(true, Ordering::Release);
        lift_dock_window(&dock);
    }
    schedule_notch_handoff(app);
    let _ = app.emit("booki://reveal", ());
}

/// Set the dock's anchored edge (used when the user drags the notch to a screen
/// edge, or clicks a notch that lives on another edge). Persists, repositions
/// both windows, and tells the dock to re-read.
#[tauri::command]
pub(crate) fn set_dock_edge(app: AppHandle, edge: String) {
    // Only `edge`: the notch follows the dock now, and a patch naming a legacy
    // field (such as `notchEdge`) is rejected whole, so the move never saved.
    if let Err(error) = config::patch(serde_json::json!({ "edge": edge })) {
        eprintln!("[booki] set_dock_edge failed: {error}");
        return;
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = position_dock(&dock, &edge);
    }
    if let Some(notch) = app.get_webview_window("notch") {
        let _ = position_notch(&notch, &edge);
    }
    let _ = app.emit("booki://config-changed", ());
}

/// Open the quick launcher: the dock frontend reveals itself and shows the
/// search box; the dock window takes keyboard focus so typing goes there.
pub(crate) fn show_launcher(app: &AppHandle) {
    if FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        return;
    }
    if bar::call(Call::Open("launcher", serde_json::json!({}))) {
        return;
    }
    if let Some(dock) = app.get_webview_window("dock") {
        let _ = dock.set_focus();
    }
    let _ = app.emit("booki://launcher", ());
}

/// The shortcut of one pin was pressed. The dock's page opens it; what shows a
/// panel also takes the keyboard, so Escape and the arrows work at once.
pub(crate) fn activate_pin(app: &AppHandle, id: &str) {
    fn find<'a>(items: &'a [config::PinnedApp], id: &str) -> Option<&'a config::PinnedApp> {
        items.iter().find_map(|item| {
            (item.id == id)
                .then_some(item)
                .or_else(|| find(&item.children, id))
        })
    }
    if FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        return;
    }
    if bar::call(Call::Pin(id.into())) {
        return;
    }
    let shows_panel = find(&config::snapshot().pinned, id)
        .is_some_and(|pin| matches!(pin.kind.as_str(), "group" | "folder" | "widget"));
    if shows_panel {
        if let Some(dock) = app.get_webview_window("dock") {
            let _ = dock.set_focus();
        }
    }
    let _ = app.emit("booki://activate-pin", id);
}

pub(crate) fn toggle_dock(app: &AppHandle) {
    if FULLSCREEN_BLACKOUT.load(Ordering::Relaxed) {
        return;
    }
    if bar::call(Call::Toggle) {
        return;
    }
    // Let the dock frontend tuck/summon so hiddenState, polls, and the notch
    // stay in sync — bare show/hide left JS thinking the opposite of reality.
    let _ = app.emit("booki://toggle-dock", ());
}
