//! What is in front: which app, how much of the screen it takes, and what kind.
use super::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::POINT;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::GetMonitorInfoW;
use windows::Win32::Graphics::Gdi::MonitorFromPoint;
use windows::Win32::Graphics::Gdi::MonitorFromWindow;
use windows::Win32::Graphics::Gdi::MONITORINFO;
use windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST;
use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::Win32::UI::WindowsAndMessaging::GetWindow;
use windows::Win32::UI::WindowsAndMessaging::GetWindowLongW;
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::Win32::UI::WindowsAndMessaging::IsIconic;
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
use windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE;
use windows::Win32::UI::WindowsAndMessaging::GW_OWNER;
use windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW;

/// The desktop, the taskbar, and the Alt-Tab / Task View / Snap-layout
/// overlays. The overlays are borderless, cover the whole monitor and come to
/// the front for a moment while switching apps: never a maximized or a
/// fullscreen app.
pub(crate) fn is_shell_class(class: &str) -> bool {
    matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "MultitaskingViewFrame"
            | "XamlExplorerHostIslandWindow"
    )
}

/// The window the person is working in. A browser's menu, extension flyout or
/// download bubble is its own popup in front of the browser; taking it for the
/// app made Booki think the maximized browser was gone (#145). Stops at an
/// owner that is hidden or minimized: some toolkits own every real window
/// through an invisible one.
pub(crate) fn foreground_app() -> HWND {
    unsafe {
        let mut hwnd = GetForegroundWindow();
        for _ in 0..8 {
            match GetWindow(hwnd, GW_OWNER) {
                Ok(owner)
                    if !owner.is_invalid()
                        && IsWindowVisible(owner).as_bool()
                        && !IsIconic(owner).as_bool() =>
                {
                    hwnd = owner;
                }
                _ => break,
            }
        }
        hwnd
    }
}

/// Only identify the foreground capture UI; never read captured content.
pub(crate) fn foreground_is_capture() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let path = unsafe { process_image_path(pid) }.unwrap_or_default();
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    matches!(
        exe.to_ascii_lowercase().as_str(),
        "snippingtool.exe" | "screenclippinghost.exe" | "snipandsketch.exe"
    )
}

/// Title and process name, both already lowercase. Players match by exe so a
/// fullscreen file with no site name still counts. Streaming sites match by
/// a distinctive word in the window title.
pub(crate) fn looks_like_video(title: &str, exe: &str) -> bool {
    const PLAYERS: &[&str] = &[
        "vlc.exe",
        "mpv.exe",
        "mpc-hc.exe",
        "mpc-hc64.exe",
        "mpc-be.exe",
        "mpc-be64.exe",
        "potplayer.exe",
        "potplayer64.exe",
        "potplayermini.exe",
        "potplayermini64.exe",
        "kmplayer.exe",
        "gom.exe",
        "smplayer.exe",
        "kodi.exe",
        "wmplayer.exe",
        "mpc-qt.exe",
        "nvlc.exe",
    ];
    if PLAYERS.contains(&exe) {
        return true;
    }
    const MARKS: &[&str] = &[
        "youtube",
        "netflix",
        "twitch",
        "disney+",
        "disney plus",
        "prime video",
        "crunchyroll",
        "vimeo",
        "dailymotion",
        "pluto tv",
        "paramount+",
        "paramount plus",
        "hulu",
        "mubi",
        "jellyfin",
        " - kick",
        "| kick",
    ];
    // "dashboard" contains "hbo". Only match the standalone channel name.
    title
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word == "hbo")
        || MARKS.iter().any(|mark| title.contains(mark))
}

/// A creative app stays in front of the notch even when its window is maximized.
/// Checked after video, so a YouTube tab titled "Figma tutorial" stays a video.
pub(crate) fn looks_like_creative(title: &str, exe: &str) -> bool {
    const EXES: &[&str] = &[
        "blender.exe",
        "figma.exe",
        "resolve.exe",
        "krita.exe",
        "clipstudio.exe",
        "clipstudiopaint.exe",
        "audacity.exe",
        "reaper.exe",
        "inkscape.exe",
        "gimp-2.10.exe",
        "obs64.exe",
        "obs32.exe",
        "c4d.exe",
        "maya.exe",
        "zbrush.exe",
    ];
    if EXES.contains(&exe)
        || exe.contains("photoshop")
        || exe.contains("premiere")
        || exe.contains("illustrator")
        || exe.contains("afterfx")
        || exe.contains("lightroom")
        || exe.contains("affinity")
    {
        return true;
    }
    ["figma", "davinci resolve", "clip studio", "blender"]
        .iter()
        .any(|mark| title.contains(mark))
}

/// The game itself, not the store. A maximized window is decided separately.
pub(crate) fn looks_like_game(exe: &str) -> bool {
    const GAMES: &[&str] = &[
        "cs2.exe",
        "dota2.exe",
        "hl2.exe",
        "rocketleague.exe",
        "league of legends.exe",
        "robloxplayerbeta.exe",
        "minecraft.windows.exe",
        "r5apex.exe",
        "gta5.exe",
        "eldenring.exe",
        "cyberpunk2077.exe",
        "ffxiv_dx11.exe",
        "overwatch.exe",
        "wow.exe",
        "osu!.exe",
    ];
    exe.contains("win64-shipping") || GAMES.contains(&exe)
}

pub(crate) fn looks_like_code(exe: &str) -> bool {
    matches!(
        exe,
        "cursor.exe"
            | "code.exe"
            | "devenv.exe"
            | "idea64.exe"
            | "pycharm64.exe"
            | "webstorm64.exe"
            | "rider64.exe"
            | "clion64.exe"
            | "goland64.exe"
            | "rustrover64.exe"
            | "windowsterminal.exe"
            | "wt.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "cmd.exe"
    )
}

/// What the person is doing in the foreground window: video, a creative app,
/// code, a game, or the desk. Video wins over a creative word in the title.
/// File name of the foreground window's program, lowercased ("code.exe"),
/// so the dock can stay tucked away over apps the person listed.
pub(crate) fn foreground_exe() -> String {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return String::new();
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let path = unsafe { process_image_path(pid) }.unwrap_or_default();
    path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// `notch` is the asking window: a video or a game on another monitor does
/// not own its screen, so there it counts as the desk.
pub(crate) fn foreground_place(notch: isize) -> &'static str {
    let hwnd = foreground_app();
    if hwnd.0.is_null() {
        return "desk";
    }
    let elsewhere = notch != 0
        && unsafe {
            MonitorFromWindow(HWND(notch as *mut _), MONITOR_DEFAULTTONEAREST)
                != MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
        };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let path = unsafe { process_image_path(pid) }.unwrap_or_default();
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    let title = window_title(hwnd).to_lowercase();
    if looks_like_video(&title, exe) {
        return if elsewhere { "desk" } else { "video" };
    }
    if looks_like_creative(&title, exe) {
        return "creative";
    }
    if looks_like_code(exe) {
        return "code";
    }
    if looks_like_game(exe) && !elsewhere {
        return "game";
    }
    "desk"
}

/// A real desktop foreground, as opposed to a gap while switching apps.
pub(crate) fn desktop_foreground() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        matches!(
            String::from_utf16_lossy(&buf[..n.max(0) as usize]).as_str(),
            "Progman" | "WorkerW"
        )
    }
}

/// True if the foreground window (not the desktop, not our own dock) overlaps
/// the given dock rectangle (left, top, right, bottom) — used for smart hide.
pub(crate) fn foreground_occludes(dl: i32, dt: i32, dr: i32, db: i32, self_hwnd: isize) -> bool {
    unsafe {
        let hwnd = foreground_app();
        if hwnd.0.is_null() || hwnd.0 as isize == self_hwnd {
            return false;
        }
        // Any window belonging to Booki itself (dock, notch, settings) doesn't
        // count as "another app" — so editing Settings keeps the dock visible for
        // live preview instead of tucking it away.
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        if class == "Progman" || class == "WorkerW" {
            return false; // desktop is in front → show the dock
        }
        // The shell / taskbar don't count as "an app".
        if class == "Shell_TrayWnd" || class == "Shell_SecondaryTrayWnd" {
            return false;
        }
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        // Floating tool palettes (Photoshop, Figma, Clip Studio…) are often
        // WS_EX_TOOLWINDOW and only nick the dock edge — ignoring them keeps
        // smart-hide quiet for creative apps with many floaters.
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        if dr <= dl || db <= dt {
            return false;
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return false;
        }
        let ol = wr.left.max(dl);
        let ot = wr.top.max(dt);
        let or = wr.right.min(dr);
        let ob = wr.bottom.min(db);
        let ow = or - ol;
        let oh = ob - ot;
        if ow <= 0 || oh <= 0 {
            return false;
        }
        // Require meaningful coverage of the dock strip — a 2px graze from a
        // floating inspector must not tuck the bar.
        let dock_w = dr - dl;
        let dock_h = db - dt;
        if dock_w >= dock_h {
            // Horizontal dock: need a chunk along the bar and most of its depth.
            ow >= (dock_w / 5).max(48) && oh >= (dock_h / 2).max(10)
        } else {
            // Vertical dock: same idea, swapped axes.
            oh >= (dock_h / 5).max(48) && ow >= (dock_w / 2).max(10)
        }
    }
}

/// True while the user works in an app that owns the screen: the foreground
/// window is maximized, or snapped to cover its monitor's whole work area.
/// The smart notch steps aside for these instead of sitting over a browser
/// or an editor. The desktop, the shell and Booki's own windows never count.
/// Like `foreground_maximized`, only for the monitor `notch` is on (0 = any).
pub(crate) fn foreground_maximized_on(notch: isize) -> bool {
    let notch_mon = (notch != 0)
        .then(|| unsafe { MonitorFromWindow(HWND(notch as *mut _), MONITOR_DEFAULTTONEAREST) });
    use windows::Win32::UI::WindowsAndMessaging::IsZoomed;
    unsafe {
        let hwnd = foreground_app();
        if hwnd.0.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        if is_shell_class(&window_class(hwnd)) {
            return false;
        }
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if notch_mon.is_some_and(|m| MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != m) {
            return false;
        }
        if IsZoomed(hwnd).as_bool() {
            return true;
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return false;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        // A few px of slack for the invisible resize borders Windows adds.
        let w = mi.rcWork;
        wr.left <= w.left + 8
            && wr.top <= w.top + 8
            && wr.right >= w.right - 8
            && wr.bottom >= w.bottom - 8
    }
}

/// True if a fullscreen game / movie / presentation is running — so Booki can get
/// completely out of the way (e.g. not cover subtitles or a game).
/// Like `is_fullscreen`, but only for the monitor `dock` is on (0 = any): a
/// game on another screen must not black out the dock.
pub(crate) fn is_fullscreen_on(dock: isize) -> bool {
    unsafe {
        let dock_mon =
            (dock != 0).then(|| MonitorFromWindow(HWND(dock as *mut _), MONITOR_DEFAULTTONEAREST));
        let on_dock_screen = |w: HWND| {
            dock_mon.map_or(true, |m| {
                MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == m
            })
        };
        // 1) The shell's own "user is busy" state: fullscreen DirectX game,
        // presentation mode, or a busy/fullscreen app (movies). This is exactly
        // what Windows uses to suppress its own notifications.
        use windows::Win32::UI::Shell::{
            SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        };
        if let Ok(state) = SHQueryUserNotificationState() {
            // Intentionally ignore QUNS_BUSY — Windows uses it for many
            // non-fullscreen "quiet" moments and it caused false Booki blackouts.
            if (state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE)
                && on_dock_screen(foreground_app())
            {
                return true;
            }
        }
        // 2) Fallback: the foreground window covers the WHOLE monitor (borderless
        // fullscreen video like YouTube/VLC). Ignore the desktop and the shell.
        let hwnd = foreground_app();
        if hwnd.0.is_null() {
            return false;
        }
        // The dock covers its work area while the bar is being dragged.
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        if is_shell_class(&window_class(hwnd)) {
            return false;
        }
        if !on_dock_screen(hwnd) {
            return false;
        }
        // A normal MAXIMIZED window also covers the monitor when the taskbar is
        // set to auto-hide — so require the window to be borderless (no caption),
        // which true fullscreen apps are but maximized ones aren't. A caption is
        // both bits; a lone thin border (some players) is still borderless.
        use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, WS_CAPTION};
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        if (style & WS_CAPTION.0 as i32) == WS_CAPTION.0 as i32 {
            return false;
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return false;
        }
        let cx = (wr.left + wr.right) / 2;
        let cy = (wr.top + wr.bottom) / 2;
        let hmon = MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
    }
}

#[cfg(test)]
mod video_tests {
    use super::{looks_like_creative, looks_like_game, looks_like_video};

    #[test]
    fn streaming_titles_and_players_count_spotify_does_not() {
        assert!(looks_like_video(
            "lofi hip hop - youtube - google chrome",
            "chrome.exe"
        ));
        assert!(looks_like_video("stranger things - netflix", "msedge.exe"));
        assert!(looks_like_video("a film", "vlc.exe"));
        assert!(looks_like_video("a film - hbo max", "msedge.exe"));
        assert!(!looks_like_video("my dashboard", "msedge.exe"));
        assert!(!looks_like_video("album - spotify", "spotify.exe"));
        assert!(!looks_like_video("document - word", "winword.exe"));
        // Video is matched on its own. foreground_place asks this before
        // the creative check, so a Figma tutorial on YouTube stays a video.
        assert!(looks_like_video("figma tutorial - youtube", "chrome.exe"));
    }

    #[test]
    fn creative_stays_and_a_game_exe_is_a_game() {
        assert!(looks_like_creative("poster - figma", "chrome.exe"));
        assert!(looks_like_creative("", "blender.exe"));
        assert!(!looks_like_creative("inbox - gmail", "chrome.exe"));
        assert!(looks_like_game("fortniteclient-win64-shipping.exe"));
        assert!(looks_like_game("cs2.exe"));
        assert!(!looks_like_game("steam.exe"));
        assert!(!looks_like_game("photoshop.exe"));
    }
}
