//! Protocol 2 is deliberately separate from the old recorder and editor.
//! Pulse is available on x64. The older ARM64 tools retain their existing workflow.
pub(crate) const AVAILABLE: bool = cfg!(target_arch = "x86_64");

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed(u64),
    Missing,
    Failed,
    CableMissing,
    CableReady(bool),
    CableDefault,
    CableReview,
    CableUnknown,
    Downloaded,
    Meter(u32),
    Unsupported,
    Cancelled,
    InstallFailed,
    Restart,
    Recheck,
    Live,
    Stopped,
    DownloadFailed,
}
pub(crate) fn index(effect: &str) -> Option<usize> {
    match effect {
        "mic" => Some(0),
        "afx" => Some(7),
        "green" => Some(1),
        "blur" => Some(2),
        "audio" | "cable-mic" | "cable-send" | "cable-extra" | "cable-list" | "prepare" => Some(3),
        "meter" => Some(4),
        "install-voice" | "install-cable" => Some(5),
        "start" => Some(6),
        _ => None,
    }
}
#[cfg(any(windows, test))]
fn parse(ok: bool, stdout: &str) -> Outcome {
    if !ok {
        return if stdout.lines().last() == Some("ERROR MISSING") {
            Outcome::Missing
        } else {
            Outcome::Failed
        };
    }
    if stdout.lines().last() != Some("OK") {
        return Outcome::Failed;
    }
    for line in stdout.lines() {
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if let ["ACTIVE", "PRIVATE_KIB", private, "WORKING_KIB", working, "PEAK_WORKING_KIB", peak] =
            fields.as_slice()
        {
            if let (Ok(_), Ok(n), Ok(_)) = (
                private.parse::<u64>(),
                working.parse::<u64>(),
                peak.parse::<u64>(),
            ) {
                return Outcome::Passed(n.div_ceil(1024));
            }
        }
    }
    Outcome::Failed
}
#[cfg(any(windows, test))]
fn plan(ok: bool, text: &str) -> Outcome {
    use Outcome::*;
    if !ok {
        return CableUnknown;
    }
    let lines: Vec<_> = text.lines().collect();
    match lines.as_slice() {
        ["CABLE_ROUTE ABSENT", "ADAPTERS 0 PLAYBACK 0 RECORDING 0", "AFX PRESENT"] => CableMissing,
        ["CABLE_ROUTE ABSENT", "ADAPTERS 0 PLAYBACK 0 RECORDING 0", "AFX MISSING"] => CableMissing,
        ["CABLE_ROUTE READY", counts, "AFX PRESENT" | "AFX MISSING"] => match *counts {
            "ADAPTERS 1 PLAYBACK 2 RECORDING 1" => CableReady(true),
            "ADAPTERS 1 PLAYBACK 1 RECORDING 1" => CableReady(false),
            _ => CableUnknown,
        },
        ["CABLE_ROUTE DEFAULT", _, _] => CableDefault,
        ["CABLE_ROUTE REVIEW", _, _] => CableReview,
        _ => CableUnknown,
    }
}
pub(crate) static RESULTS: std::sync::Mutex<[Option<Outcome>; 9]> =
    std::sync::Mutex::new([None; 9]);
pub(crate) static RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

// Remember a completed driver install even if a rescan still reports
// no endpoints. Rechecking or switching pages must never offer a second copy.
pub(crate) static CABLE_RESTART: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static VOICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static TESTING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) static PEAK_INPUT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Resolve a Windows role to one visible endpoint per session. Never switch
/// the device underneath a confirmed microphone test or transmission.
pub(crate) fn resolve_input<'a>(
    entries: &'a [(String, String, String)],
    choice: &str,
) -> Option<(&'a str, &'a str)> {
    let mut found = entries.iter().filter(|(flags, id, _)| match choice {
        "" => matches!(flags.as_str(), "1" | "3"),
        "communications" => matches!(flags.as_str(), "2" | "3"),
        fixed => fixed == id,
    });
    let (_, id, label) = found.next()?;
    found
        .next()
        .is_none()
        .then_some((id.as_str(), label.as_str()))
}

fn inputs(text: &str) -> Vec<(String, String, String)> {
    text.lines()
        .take(128)
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (flags, id, name) = (fields.next()?, fields.next()?, fields.next()?);
            if !matches!(flags, "0" | "1" | "2" | "3")
                || id.len() != 64
                || !id.bytes().all(|b| b.is_ascii_hexdigit())
                || name.is_empty()
                || name.chars().any(char::is_control)
                || fields.next().is_some()
            {
                return None;
            }
            Some((flags.to_owned(), id.into(), name.chars().take(90).collect()))
        })
        .collect()
}
pub(crate) static PANEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
fn local_profile(opts: &crate::config::MediaTools) -> &str {
    match opts.pulse_denoise.as_str() {
        "" => "light",
        s => s,
    }
}
#[cfg(windows)]
static PANEL_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Restore only the panel launched by this dock. A window title or class
/// alone can't establish that it belongs to the verified companion.
#[cfg(windows)]
pub(crate) fn show_panel() -> bool {
    use std::sync::atomic::Ordering::Acquire;
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{FALSE, HWND, LPARAM, TRUE},
            UI::WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic,
                SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
            },
        },
    };
    if !PANEL.load(Acquire) || STOP.load(Acquire) {
        return false;
    }
    let pid = PANEL_PID.load(Acquire);
    if pid == 0 {
        return true;
    }
    unsafe extern "system" fn restore(window: HWND, target: LPARAM) -> BOOL {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(window, Some(&mut owner));
            if owner != target.0 as u32 || owner != PANEL_PID.load(Acquire) {
                return TRUE;
            }
            let mut name = [0u16; 64];
            let n = GetClassNameW(window, &mut name);
            if n > 0
                && name[..n as usize]
                    .iter()
                    .copied()
                    .eq("BookiPulseLive".encode_utf16())
            {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindowAsync(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
                return FALSE;
            }
        }
        TRUE
    }
    unsafe {
        let _ = EnumWindows(Some(restore), LPARAM(pid as isize));
    }
    true
}
#[cfg(windows)]
fn close_panel(child: &mut std::process::Child) {
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM, TRUE, WPARAM},
            UI::WindowsAndMessaging::{
                EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
            },
        },
    };
    unsafe extern "system" fn close(hwnd: HWND, target: LPARAM) -> BOOL {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid == target.0 as u32 {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        TRUE
    }
    // Allow Pulse to clear shared frames and release the camera before a forced exit.
    unsafe {
        let _ = EnumWindows(Some(close), LPARAM(child.id() as isize));
    }
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let _ = child.kill();
    let _ = child.wait();
}
#[cfg(windows)]
pub(crate) fn preview(opts: crate::config::MediaTools, notify: impl Fn() + Send + 'static) -> bool {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        sync::atomic::Ordering,
        time::Duration,
    };
    if !opts.pulse || RUNNING.swap(true, Ordering::AcqRel) {
        return false;
    }
    STOP.store(false, Ordering::Release);
    PANEL.store(true, Ordering::Release);
    std::thread::spawn(move || {
        let launch = || -> Option<()> {
            let path = crate::media_update::voice_pack::worker(local_profile(&opts))?;
            if STOP.load(Ordering::Acquire) {
                return Some(());
            }
            let mut child = Command::new(&path)
                .arg("--preview")
                .current_dir(path.parent()?)
                .env("BOOKI_PULSE_INPUT", &opts.pulse_input)
                .env("BOOKI_PULSE_DENOISE", local_profile(&opts))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
                .ok()?;
            PANEL_PID.store(child.id(), Ordering::Release);
            loop {
                match child.try_wait() {
                    Ok(Some(code)) => return code.success().then_some(()),
                    Ok(None) if !STOP.load(Ordering::Acquire) => {
                        std::thread::sleep(Duration::from_millis(180))
                    }
                    _ => {
                        close_panel(&mut child);
                        return Some(());
                    }
                }
            }
        };
        let failed = launch().is_none();
        PANEL_PID.store(0, Ordering::Release);
        RESULTS.lock().unwrap_or_else(|e| e.into_inner())[8] = failed.then_some(Outcome::Failed);
        PANEL.store(false, Ordering::Release);
        RUNNING.store(false, Ordering::Release);
        notify();
    });
    true
}

/// Keep only the USB vendor and product, never the serial or interface path.
fn usb_model(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let model = lower.strip_prefix(r"\\?\usb#vid_")?.split('#').next()?;
    let (vendor, product) = model.split_once("&pid_")?;
    let product = product.split('&').next()?;
    if [vendor, product]
        .iter()
        .all(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        Some(format!(
            "VID {} · PID {}",
            vendor.to_ascii_uppercase(),
            product.to_ascii_uppercase()
        ))
    } else {
        None
    }
}

#[cfg(windows)]
pub(crate) fn camera_models() -> Vec<String> {
    use windows::Devices::Enumeration::{DeviceClass, DeviceInformation};
    let _runtime = crate::win::MediaRuntime::new();
    // Enumerate video interfaces without activating a stream or downloading Pulse.
    let Ok(devices) = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture)
        .and_then(|op| op.join())
    else {
        return Vec::new();
    };
    let mut out: Vec<_> = (0..devices.Size().unwrap_or(0).min(64))
        .filter_map(|i| usb_model(&devices.GetAt(i).ok()?.Id().ok()?.to_string_lossy()))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(windows)]
pub(crate) fn sources() -> Vec<(String, String, String)> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let Some(path) = crate::media_update::pulse_worker() else {
        return vec![];
    };
    RESULTS.lock().unwrap_or_else(|e| e.into_inner())[8] = None;
    crate::media_update::voice_pack::discover();
    // Inventory is read-only. The local voice model is loaded only on request.
    let route = run("audio");
    RESULTS.lock().unwrap_or_else(|e| e.into_inner())[3] = Some(route);
    let out = Command::new(&path)
        .arg("--local-inputs")
        .current_dir(path.parent().unwrap())
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match out {
        Ok(out) if out.status.success() && out.stdout.len() <= 65536 => {
            inputs(&String::from_utf8_lossy(&out.stdout))
        }
        _ => vec![],
    }
}

#[cfg(windows)]
pub(crate) fn run(effect: &str) -> Outcome {
    configured(effect, &crate::config::MediaTools::default(), || {})
}

#[cfg(windows)]
pub(crate) fn configured(
    effect: &str,
    opts: &crate::config::MediaTools,
    notify: impl Fn(),
) -> Outcome {
    let attempt = || -> Option<Outcome> {
        let slot = index(effect)?;
        if slot == 5 {
            if effect == "install-cable" {
                if CABLE_RESTART.load(std::sync::atomic::Ordering::Acquire) {
                    return Some(Outcome::Restart);
                }
                let check = probe("mic", opts, index("mic")?).unwrap_or(Outcome::Failed);
                RESULTS.lock().unwrap_or_else(|e| e.into_inner())[0] = Some(check);
                if !matches!(check, Outcome::Passed(_)) {
                    return Some(Outcome::Failed);
                }
            }
            let outcome = crate::pulse_install::install(effect == "install-cable");
            if effect == "install-cable" && outcome == Outcome::Restart {
                CABLE_RESTART.store(true, std::sync::atomic::Ordering::Release);
            }
            return Some(outcome);
        }
        if effect == "start" {
            if !matches!(run("audio"), Outcome::CableReady(_)) {
                return None;
            }
            return voice(opts, notify);
        }
        if effect == "prepare" {
            let may_download = matches!(RESULTS.lock().ok()?[0], Some(Outcome::Passed(_)));
            if !may_download {
                return None;
            }
            let current = run("audio");
            if current != Outcome::CableMissing {
                return Some(current);
            }
            return Some(if crate::media_update::prepare_cable().is_some() {
                Outcome::Downloaded
            } else {
                Outcome::DownloadFailed
            });
        }
        probe(effect, opts, slot)
    };
    attempt().unwrap_or(Outcome::Failed)
}
#[cfg(windows)]
fn probe(effect: &str, opts: &crate::config::MediaTools, slot: usize) -> Option<Outcome> {
    use std::{
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let args: &[&str] = match effect {
        "mic" => &["--probe-local"],
        "afx" => &["--probe", "mic"],
        "audio" => &["--audio-plan"],
        "meter" => &["--test-input"],
        "cable-mic" => &["--cable-settings", "mic"],
        "cable-send" => &["--cable-settings", "send"],
        "cable-extra" => &["--cable-settings", "extra"],
        "cable-list" => &["--cable-settings", "list"],
        _ => &["--probe", effect],
    };
    let path = if effect == "mic" {
        crate::media_update::voice_pack::worker(local_profile(opts))?
    } else {
        crate::media_update::pulse_worker()?
    };
    let mut task = Command::new(&path)
        .args(args)
        .env("BOOKI_PULSE_INPUT", &opts.pulse_input)
        .env("BOOKI_PULSE_DENOISE", local_profile(opts))
        .current_dir(path.parent()?)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let begin = Instant::now();
    loop {
        match task.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                task.stdout
                    .take()?
                    .take(1024)
                    .read_to_string(&mut out)
                    .ok()?;
                if effect == "meter" {
                    let peak = out.trim().strip_prefix("PEAK ")?.parse::<u32>().ok()?;
                    return (status.success() && peak <= 32768).then_some(Outcome::Meter(peak));
                }
                if effect == "audio" {
                    return Some(plan(status.success(), &out));
                }
                if slot == 3 {
                    return Some(if status.success() && out.trim() == "OPENED" {
                        run("audio")
                    } else {
                        Outcome::CableUnknown
                    });
                }
                return Some(parse(status.success(), &out));
            }
            Ok(None) if begin.elapsed() < Duration::from_secs(45) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = task.kill();
                let _ = task.wait();
                return None;
            }
        }
    }
}

#[cfg(windows)]
fn voice(opts: &crate::config::MediaTools, notify: impl Fn()) -> Option<Outcome> {
    use std::{
        io::{BufRead, BufReader, Write},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        sync::atomic::Ordering,
        time::{Duration, Instant},
    };
    let path = crate::media_update::voice_pack::worker(local_profile(opts))?;
    let mut child = Command::new(&path)
        .arg("--dock-voice")
        .current_dir(path.parent()?)
        .env("BOOKI_PULSE_INPUT", &opts.pulse_input)
        .env("BOOKI_PULSE_DENOISE", local_profile(opts))
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let out = child.stdout.take()?;
    let ready = std::thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(out).read_line(&mut line).is_ok() && line.trim() == "ACTIVE"
    });
    let result = (|| {
        child.stdin.as_mut()?.write_all(b"START 1\n").ok()?;
        let begin = Instant::now();
        let mut reader = Some(ready);
        loop {
            if STOP.load(Ordering::Acquire) {
                return Some(Outcome::Stopped);
            }
            if child.try_wait().ok()?.is_some() {
                return None;
            }
            if reader.as_ref().is_some_and(|r| r.is_finished()) {
                if !reader.take()?.join().ok()? {
                    return None;
                }
                RESULTS.lock().ok()?[6] = Some(Outcome::Live);
                notify();
            }
            if reader.is_some() && begin.elapsed() > Duration::from_secs(45) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    })();
    drop(child.stdin.take());
    let _ = child.kill();
    let _ = child.wait();
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn camera_model_never_exposes_serial_or_virtual_device_paths() {
        assert_eq!(
            super::usb_model(r"\\?\USB#VID_a123&PID_45b7&MI_00#private#suffix").as_deref(),
            Some("VID A123 · PID 45B7")
        );
        for path in [
            r"\\?\SWD#vid_beef&pid_1234#test",
            r"\\?\usb#vid_beef&pid_1234hidden",
            r"\\?\usb#vid_beez&pid_1234#test",
            "",
        ] {
            assert_eq!(super::usb_model(path), None);
        }
    }
    use super::*;
    #[test]
    fn resolve_only_a_unique_visible_microphone() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let mut list = vec![
            ("1".into(), a.clone(), "USB".into()),
            ("2".into(), b.clone(), "Headset".into()),
        ];
        assert_eq!(resolve_input(&list, ""), Some((a.as_str(), "USB")));
        assert_eq!(
            resolve_input(&list, "communications"),
            Some((b.as_str(), "Headset"))
        );
        assert_eq!(resolve_input(&list, &b), Some((b.as_str(), "Headset")));
        assert_eq!(resolve_input(&list, &"e".repeat(64)), None);
        list[0].0 = "3".into();
        assert_eq!(resolve_input(&list, "communications"), None);
        assert_eq!(resolve_input(&[], ""), None);
    }
    #[test]
    fn diagnostic_response_exposes_only_a_number_or_a_closed_code() {
        let line = "ACTIVE PRIVATE_KIB 2100 WORKING_KIB 8193 PEAK_WORKING_KIB 9012\nOK\n";
        assert_eq!(parse(true, line), Outcome::Passed(9));
        assert_eq!(parse(false, line), Outcome::Failed);
        assert_eq!(parse(false, "ERROR MISSING\n"), Outcome::Missing);
        assert_eq!(parse(true, "PRIVATE DATA\nOK"), Outcome::Failed);
        assert_eq!(index("START"), None);
        assert_eq!(index("EDITOR"), None);
    }
    #[test]
    fn cable_inventory_is_independent_of_nvidia_and_rejects_ambiguous_reports() {
        let absent = "CABLE_ROUTE ABSENT\nADAPTERS 0 PLAYBACK 0 RECORDING 0\nAFX PRESENT";
        assert_eq!(plan(true, absent), Outcome::CableMissing);
        assert_eq!(
            plan(true, &absent.replace("PRESENT", "MISSING")),
            Outcome::CableMissing
        );
        assert_eq!(
            plan(true, &absent.replace("ADAPTERS 0", "ADAPTERS 1")),
            Outcome::CableUnknown
        );
        assert_eq!(plan(false, absent), Outcome::CableUnknown);
        assert_eq!(
            plan(
                true,
                "CABLE_ROUTE READY\nADAPTERS 1 PLAYBACK 2 RECORDING 1\nAFX PRESENT"
            ),
            Outcome::CableReady(true)
        );
        assert_eq!(index("install"), None);
        assert_eq!(index("cable-file"), None);
    }
    #[test]
    fn local_device_list_rejects_invalid_fields() {
        let id = "1".repeat(64);
        assert_eq!(
            inputs(&format!(
                "1\t{id}\tUSB mic\n3\tbad\tname\n2\t{id}\tmic\tbad"
            )),
            vec![("1".into(), id, "USB mic".into())]
        );
    }
    #[test]
    fn old_media_preferences_do_not_enable_pulse() {
        let tools: crate::config::MediaTools =
            serde_json::from_str(r#"{"pulso":true,"estudio":true,"mic":true}"#).unwrap();
        assert!(!tools.pulse);
        assert!(tools.pulso && tools.estudio && tools.mic);
    }
}
