//! Launching pinned apps. Uses std::process so it works without extra
//! Win32 bindings; falls back to the shell for non-executable targets.

use std::path::Path;
use std::process::Command;

/// Reject empty / NUL / clearly dangerous URI schemes before ShellExecute.
fn validate_launch_target(path: &str) -> Result<&str, String> {
    let path = path.trim();
    if path.is_empty() || path.contains('\0') {
        return Err("invalid launch path".into());
    }
    let lower = path.to_ascii_lowercase();
    // Block script / remote-code schemes; allow http(s), file paths, shell:,
    // ms-settings:, and other Windows protocol handlers users pin intentionally.
    const BLOCKED: &[&str] = &[
        "javascript:",
        "vbscript:",
        "data:",
        "ms-msdt:",
        "ms-search:",
        "search-ms:",
    ];
    for prefix in BLOCKED {
        if lower.starts_with(prefix) {
            return Err(format!("blocked launch scheme: {prefix}"));
        }
    }
    Ok(path)
}

const ERROR_ELEVATION_REQUIRED: i32 = 740;

/// Launch an app/file/shortcut by path with optional arguments. Can wait on a
/// slow disk, an offline share or a permission prompt: keep it off the UI thread.
pub fn launch(path: &str, args: &[String]) -> Result<(), String> {
    let path = validate_launch_target(path)?;
    // What Booki starts is as important as Booki is then, for as long as it
    // runs: at sign-in it was left behind every other program.
    crate::win::set_background_priority(false);
    let p = Path::new(path);

    // Direct spawn works for plain executables.
    let is_exe = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);

    if is_exe {
        let mut cmd = Command::new(path);
        // Cap args so a corrupt pin cannot flood CreateProcess.
        for a in args.iter().take(32) {
            if a.contains('\0') {
                continue;
            }
            cmd.arg(a);
        }
        // No CREATE_NO_WINDOW: it hid console programs (cmd, PowerShell, CLI
        // tools), which then ran with no window at all. Start in the app's own
        // folder, as Explorer does, not in Booki's (System32 at sign-in).
        if let Some(dir) = Path::new(path).parent().filter(|d| d.is_dir()) {
            cmd.current_dir(dir);
        }
        return match cmd.spawn() {
            Ok(_) => Ok(()),
            // An installer or tool that needs an administrator: CreateProcess
            // refuses it, the shell asks for permission.
            Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => shell_open(path, args),
            Err(e) => Err(format!("failed to launch {path}: {e}")),
        };
    }

    // For shortcuts (.lnk), folders, documents or URLs, defer to the shell.
    shell_open(path, args)
}

/// Launch with the shell's "runas" verb: Windows shows the UAC prompt and the
/// app runs as administrator. ShellExecuteExW waits for the prompt, so callers
/// keep this off the UI thread.
pub fn launch_elevated(path: &str, args: &[String]) -> Result<(), String> {
    let path = validate_launch_target(path)?;
    shell_execute(path, args, Some("runas"))
}

/// Open the file's containing folder in the file manager (selecting it on Windows).
pub fn reveal(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer reads its own command line: the quotes go around the path,
        // not around the whole switch as `arg` would put them.
        if path.contains('"') {
            return Err("invalid path".into());
        }
        Command::new("explorer")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let parent = Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".into());
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        Command::new(opener)
            .arg(parent)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// As programs read their command line: the bars before the closing quote are
/// doubled, or `"C:\Photos\"` would go on into what follows.
#[cfg_attr(not(windows), allow(dead_code))]
fn quoted(arg: &str) -> String {
    let plain: String = arg.replace('"', "").chars().take(1024).collect();
    let bars = plain.len() - plain.trim_end_matches('\\').len();
    format!("\"{plain}{}\"", "\\".repeat(bars))
}

#[cfg(windows)]
fn shell_open(path: &str, args: &[String]) -> Result<(), String> {
    shell_execute(path, args, None)
}

#[cfg(windows)]
fn shell_execute(path: &str, args: &[String], verb: Option<&str>) -> Result<(), String> {
    // ShellExecuteExW resolves shortcuts, folders, documents and URLs directly —
    // no cmd.exe in between, so paths/URLs can never be re-parsed as shell
    // syntax (%VAR% expansion, metacharacters), and no console can flash.
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let wpath = wide(path);
    let params = args
        .iter()
        .take(32)
        .filter(|a| !a.contains('\0'))
        .map(|a| quoted(a))
        .collect::<Vec<_>>()
        .join(" ");
    let wparams = wide(&params);
    let wverb = verb.map(wide);
    // Launches run on worker threads; the shell may hand the work to
    // extensions, which expect COM on the calling thread. Only the reference
    // taken here is released.
    let com = unsafe {
        use windows::Win32::System::Com::{
            CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok()
    };
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        // This thread has no message loop and may end right after: finish the
        // launch before returning. Failures are ours to report, not a dialog's.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: wverb
            .as_ref()
            .map_or(PCWSTR::null(), |verb| PCWSTR(verb.as_ptr())),
        lpFile: PCWSTR(wpath.as_ptr()),
        lpParameters: if args.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(wparams.as_ptr())
        },
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let result = unsafe { ShellExecuteExW(&mut request) };
    if com {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    match result {
        Ok(()) => Ok(()),
        // The person answered "No" to the permission prompt.
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(()),
        Err(e) => Err(format!("failed to open {path}: {e}")),
    }
}

#[cfg(not(windows))]
fn shell_execute(_path: &str, _args: &[String], _verb: Option<&str>) -> Result<(), String> {
    Err("running as administrator is only available on Windows".into())
}

#[cfg(not(windows))]
fn shell_open(path: &str, args: &[String]) -> Result<(), String> {
    // Best-effort cross-platform opener (used while developing elsewhere).
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(path)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to open {path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn an_argument_ends_where_its_quote_does() {
        assert_eq!(quoted("--flag"), "\"--flag\"");
        assert_eq!(quoted(r"C:\My Photos\"), "\"C:\\My Photos\\\\\"");
        assert_eq!(quoted(r#"a "b" c"#), "\"a b c\"");
    }
}
