//! Starting with Windows, and how much of the processor Booki asks for.
use super::*;
use std::path::Path;
use windows::core::PCWSTR;

pub(crate) const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub(crate) const RUN_VALUE: &str = env!("BOOKI_RUN");

/// Task Manager's Startup apps page keeps its own on/off switch for each Run
/// entry here, as a binary value named like the entry. The first byte is even
/// when enabled (02) and odd when the user turned it off (03).
pub(crate) const STARTUP_APPROVED_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// True when the user turned Booki off in Task Manager (or Settings > Apps >
/// Startup). The Run entry is still there in that case, but Windows skips it.
pub fn autostart_disabled_by_user() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
    let key = wide(STARTUP_APPROVED_KEY);
    let value = wide(RUN_VALUE);
    let mut data = [0u8; 64];
    let mut size = data.len() as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok()
    };
    found && size >= 1 && data[0] & 1 == 1
}

/// Turning autostart on in Booki is a fresh choice, so it also clears a
/// "disabled" mark Task Manager left behind; turning it off removes the mark.
pub(crate) fn write_startup_approved(enabled: bool) -> Result<(), String> {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE,
    };
    let key_path = wide(STARTUP_APPROVED_KEY);
    let value_name = wide(RUN_VALUE);
    unsafe {
        let mut key = HKEY::default();
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if opened.is_err() {
            return Err(format!(
                "could not open the StartupApproved key ({opened:?})"
            ));
        }
        let result = if enabled {
            // 02 followed by zeros: "enabled", with no disable time stamp.
            let mut blob = [0u8; 12];
            blob[0] = 0x02;
            let r = RegSetValueExW(
                key,
                PCWSTR(value_name.as_ptr()),
                Some(0),
                REG_BINARY,
                Some(&blob),
            );
            if r.is_err() {
                Err(format!("could not write the StartupApproved value ({r:?})"))
            } else {
                Ok(())
            }
        } else {
            let r = RegDeleteValueW(key, PCWSTR(value_name.as_ptr()));
            if r.is_err() && r != ERROR_FILE_NOT_FOUND {
                Err(format!(
                    "could not delete the StartupApproved value ({r:?})"
                ))
            } else {
                Ok(())
            }
        };
        let _ = RegCloseKey(key);
        result
    }
}

/// Add or remove the "start with Windows" entry for this exe, as the user
/// asked in Booki.
pub(crate) fn set_autostart(enabled: bool, exe: &str) -> Result<(), String> {
    write_run_value(enabled, exe)?;
    write_startup_approved(enabled)
}

/// Point an existing autostart entry at this exe (after a move or reinstall)
/// without overriding the user: when they turned Booki off in Task Manager,
/// nothing is written.
pub(crate) fn repair_autostart(exe: &str) -> Result<(), String> {
    if autostart_disabled_by_user() {
        return Ok(());
    }
    write_run_value(true, exe)
}

pub(crate) fn write_run_value(enabled: bool, exe: &str) -> Result<(), String> {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    let key_path = wide(RUN_KEY);
    let value_name = wide(RUN_VALUE);
    unsafe {
        let mut key = HKEY::default();
        let opened = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if opened.is_err() {
            return Err(format!("could not open the Run registry key ({opened:?})"));
        }
        let result = if enabled {
            // Quote the path so spaces in the install dir can't break the command.
            // --autostart tells Booki it was started at sign-in (lib.rs).
            let cmd = wide(&format!("\"{exe}\" --autostart"));
            let bytes = std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2);
            let r = RegSetValueExW(
                key,
                PCWSTR(value_name.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            );
            if r.is_err() {
                Err(format!("could not write the Run registry value ({r:?})"))
            } else {
                Ok(())
            }
        } else {
            let r = RegDeleteValueW(key, PCWSTR(value_name.as_ptr()));
            if r.is_err() && r != ERROR_FILE_NOT_FOUND {
                Err(format!("could not delete the Run registry value ({r:?})"))
            } else {
                Ok(())
            }
        };
        let _ = RegCloseKey(key);
        result
    }
}

/// Below-normal CPU priority while Windows signs in, normal afterwards.
pub(crate) fn set_background_priority(on: bool) {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    };
    let class = if on {
        BELOW_NORMAL_PRIORITY_CLASS
    } else {
        NORMAL_PRIORITY_CLASS
    };
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), class);
    }
}

/// True when the "start with Windows" entry exists and the user has not
/// turned it off in Task Manager.
pub(crate) fn get_autostart() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let key_path = wide(RUN_KEY);
    let value_name = wide(RUN_VALUE);
    let registered = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
        .is_ok()
    };
    registered && !autostart_disabled_by_user()
}

/// Quiet NSIS updates are safe only for the registered per-user installation.
/// MSI/portable copies use their original installer flow to avoid a second copy.
pub(crate) fn quiet_update_supported() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let key = wide(&format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
        env!("BOOKI_RUN")
    ));
    let value = wide("InstallLocation");
    let mut buffer = [0u16; 32768];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok()
    };
    if !found {
        return false;
    }
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    let location = String::from_utf16_lossy(&buffer[..end]);
    let registered = Path::new(location.trim_matches('"')).canonicalize().ok();
    let current = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().and_then(|parent| parent.canonicalize().ok()));
    match (registered, current) {
        (Some(a), Some(b)) => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
    }
}

pub(crate) fn lock_screen() -> Result<(), String> {
    unsafe { windows::Win32::System::Shutdown::LockWorkStation() }.map_err(|e| e.message())
}

/// Sleep, as the Start menu does it: apps are told, and may wake the PC.
pub(crate) fn sleep() -> Result<(), String> {
    let asleep = unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) };
    if asleep {
        Ok(())
    } else {
        Err(windows::core::Error::from_thread().message())
    }
}
