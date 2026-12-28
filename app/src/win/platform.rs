//! Documented backdrop capabilities and live accessibility preferences.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

// The dock and its popups share the compositor. Retry on window recreation.
static HOST_BLUR: AtomicBool = AtomicBool::new(true);

pub(crate) fn host_blur() -> bool {
    HOST_BLUR.load(Ordering::Relaxed)
}

pub(crate) fn set_host_blur(enabled: bool) {
    HOST_BLUR.store(enabled, Ordering::Relaxed);
}
use windows::core::{w, BOOL};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// Minutes since 1970 of the world, on the clock of this PC as it is on that
/// day: with summer time or without.
pub(crate) fn local_minutes(world: i64) -> i64 {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{
        FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
    };
    // Windows counts from 1601, in tenths of a microsecond.
    const MINUTE: i64 = 600_000_000;
    const BEFORE: i64 = 11_644_473_600 / 60;
    let ticks = ((world + BEFORE).max(0) * MINUTE) as u64;
    let time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut there, mut here, mut back) = (
        SYSTEMTIME::default(),
        SYSTEMTIME::default(),
        FILETIME::default(),
    );
    let done = unsafe {
        FileTimeToSystemTime(&time, &mut there)
            .and_then(|()| SystemTimeToTzSpecificLocalTime(None, &there, &mut here))
            .and_then(|()| SystemTimeToFileTime(&here, &mut back))
    };
    let ticks = (i64::from(back.dwHighDateTime) << 32) | i64::from(back.dwLowDateTime);
    done.map_or(world, |()| ticks / MINUTE - BEFORE)
}

pub struct Capabilities {
    pub system_backdrop: bool,
    pub high_contrast: bool,
    pub animations: bool,
    pub transparency: bool,
    /// Windows accent colour (`#rrggbb`); with the "Automatic" accent this is
    /// the colour Windows picked from the wallpaper.
    pub accent: Option<String>,
    /// The app mode is light: what a theme left to the system follows.
    pub apps_light: bool,
    /// Accessibility > Text size, in percent (100–225).
    pub text_scale: u32,
}

/// A DWORD under HKCU, or None when it is missing.
fn user_dword(key: windows::core::PCWSTR, value: windows::core::PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut length = 4u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut length),
        )
    };
    result.is_ok().then_some(data)
}

/// `AccentColor` is stored as 0xAABBGGRR.
fn accent_hex(abgr: u32) -> String {
    let r = abgr & 0xff;
    let g = (abgr >> 8) & 0xff;
    let b = (abgr >> 16) & 0xff;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

pub fn capabilities() -> Capabilities {
    unsafe {
        let mut text = [0u16; 32];
        let mut size = std::mem::size_of_val(&text) as u32;
        let result = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        );
        let build = if result.is_ok() {
            String::from_utf16_lossy(
                &text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())],
            )
            .parse()
            .unwrap_or(0)
        } else {
            0
        };
        let mut contrast = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&mut contrast as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let mut animations = BOOL(1);
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut animations as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let mut transparent = 1u32;
        let mut length = 4u32;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut transparent as *mut u32).cast()),
            Some(&mut length),
        );
        let high_contrast = contrast.dwFlags.contains(HCF_HIGHCONTRASTON);
        let personalize = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        Capabilities {
            system_backdrop: build >= 22621,
            high_contrast,
            animations: animations.as_bool(),
            transparency: transparent != 0 && !high_contrast,
            accent: user_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"))
                .map(accent_hex),
            apps_light: user_dword(personalize, w!("AppsUseLightTheme")) != Some(0),
            text_scale: user_dword(
                w!("Software\\Microsoft\\Accessibility"),
                w!("TextScaleFactor"),
            )
            .map_or(100, |scale| scale.clamp(100, 225)),
        }
    }
}

/// Mica is applied only to the Settings HWND; floating dock geometry stays independent.
pub fn settings_backdrop(hwnd: isize, enabled: bool, dark: bool) -> bool {
    system_backdrop(hwnd, enabled, dark, false)
}

pub fn system_backdrop(hwnd: isize, enabled: bool, dark: bool, acrylic: bool) -> bool {
    unsafe {
        let value = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut c_void),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&value as *const BOOL).cast(),
            std::mem::size_of_val(&value) as u32,
        );
    }
    let caps = capabilities();
    let allowed = enabled && caps.system_backdrop && caps.transparency;
    let value = if allowed && acrylic {
        windows::Win32::Graphics::Dwm::DWMSBT_TRANSIENTWINDOW
    } else if allowed {
        DWMSBT_MAINWINDOW
    } else {
        DWMSBT_NONE
    };
    let applied = unsafe {
        DwmSetWindowAttribute(
            HWND(hwnd as *mut c_void),
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&value as *const windows::Win32::Graphics::Dwm::DWM_SYSTEMBACKDROP_TYPE).cast(),
            std::mem::size_of_val(&value) as u32,
        )
        .is_ok()
    };
    // A system backdrop only shows through the client area where the frame
    // is extended into it; without this what is clear reads as black.
    let inset = if allowed && applied { -1 } else { 0 };
    let margins = windows::Win32::UI::Controls::MARGINS {
        cxLeftWidth: inset,
        cxRightWidth: inset,
        cyTopHeight: inset,
        cyBottomHeight: inset,
    };
    let extended =
        unsafe { DwmExtendFrameIntoClientArea(HWND(hwnd as *mut c_void), &margins).is_ok() };
    allowed && applied && extended
}

/// While something is dragged, that is asked again and again. What was pressed
/// comes with its own message (`bar::hands`): by then it may be up already.
pub fn escape_is_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_ESCAPE};
    unsafe { GetKeyState(i32::from(VK_ESCAPE.0)) < 0 }
}
/// How long ago the program was opened, before any line of it was run.
pub(crate) fn open_for() -> std::time::Duration {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let [mut opened, mut ended, mut inside, mut own] = [FILETIME::default(); 4];
    let process = unsafe { GetCurrentProcess() };
    let told = unsafe { GetProcessTimes(process, &mut opened, &mut ended, &mut inside, &mut own) };
    if told.is_err() {
        return std::time::Duration::ZERO;
    }
    let whole =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let now = whole(unsafe { GetSystemTimeAsFileTime() });
    std::time::Duration::from_nanos(now.saturating_sub(whole(opened)) * 100)
}

/// This thread is for the efficient cores and a low clock (EcoQoS). Before
/// Windows 11 it is only a hint; without it the thread works as any other.
pub(crate) fn spend_little() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadInformation, ThreadPowerThrottling,
        THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        THREAD_POWER_THROTTLING_STATE,
    };
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
    };
    let done = unsafe {
        SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            std::ptr::from_ref(&state).cast(),
            size_of_val(&state) as u32,
        )
    };
    if let Err(error) = done {
        log::debug!("This thread spends as any other: {error}");
    }
}

/// What was only needed to begin, or for something large that was closed, is
/// left to Windows: it takes the room when another program wants it. Once each
/// time, never by the clock.
pub(crate) fn give_back(after: std::time::Duration) {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    static WAITS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    if WAITS.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(after);
        WAITS.store(false, Ordering::Relaxed);
        let done = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
        if let Err(error) = done {
            log::debug!("Nothing was given back: {error}");
        }
    });
}

/// If Booki comes down or stops answering, Windows opens it again: at once, and
/// only when it had been open for a minute, so it can never go round in circles.
pub(crate) fn come_back() {
    use windows::Win32::System::Recovery::{
        RegisterApplicationRestart, RESTART_NO_PATCH, RESTART_NO_REBOOT,
    };
    let flags = RESTART_NO_PATCH | RESTART_NO_REBOOT;
    if let Err(error) = unsafe { RegisterApplicationRestart(None, flags) } {
        log::warn!("Windows will not open Booki again by itself: {error}");
    }
}
