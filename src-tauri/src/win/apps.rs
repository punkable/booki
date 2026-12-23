//! Installed apps: what a shortcut points at, and what a program is called.
use super::*;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// Resolve a .lnk shortcut to its target path (public wrapper — used to map
/// Recent-folder entries and pinned shortcuts to their real files).
pub(crate) fn shortcut_target(path: &str) -> Option<String> {
    unsafe { resolve_shortcut_target(path) }
}

/// Discover packaged Windows apps from the native AppsFolder namespace.
/// No PowerShell process, registry scraping, account or network is needed.
pub(crate) fn packaged_apps() -> Vec<(String, String)> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName,
        SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
    };
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Vec<(String, String)>> {
            let folder: IShellItem =
                SHCreateItemFromParsingName(PCWSTR(wide("shell:AppsFolder").as_ptr()), None)?;
            let enumeration: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut apps = Vec::new();
            for _ in 0..2048 {
                let mut items = [None];
                let mut fetched = 0;
                if enumeration.Next(&mut items, Some(&mut fetched)).is_err() {
                    break;
                }
                if fetched == 0 {
                    break;
                }
                let Some(item) = items[0].take() else {
                    continue;
                };
                let Ok(display) = item.GetDisplayName(SIGDN_NORMALDISPLAY) else {
                    continue;
                };
                let name = display.to_string().unwrap_or_default();
                CoTaskMemFree(Some(display.0.cast()));
                let Ok(parsing) = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) else {
                    continue;
                };
                let path = parsing.to_string().unwrap_or_default();
                CoTaskMemFree(Some(parsing.0.cast()));
                // AUMIDs containing '!' identify packaged apps; .lnk discovery
                // remains the authoritative source for classic desktop apps.
                if let Some(aumid) = path.rsplit('\\').next().filter(|p| p.contains('!')) {
                    if !name.is_empty() {
                        apps.push((name, format!("shell:AppsFolder\\{aumid}")));
                    }
                }
            }
            Ok(apps)
        })();
        if initialized {
            windows::Win32::System::Com::CoUninitialize();
        }
        result.unwrap_or_default()
    }
}

/// What Windows calls an item such as `shell:AppsFolder\<id>`; None when it
/// does not exist (a Store app that is not installed).
pub(crate) fn shell_name(path: &str) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
    let path = wide(&path.replace('/', "\\"));
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let name = (|| {
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
            let display = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
            let name = display.to_string().ok();
            CoTaskMemFree(Some(display.0.cast()));
            name
        })();
        if initialized {
            windows::Win32::System::Com::CoUninitialize();
        }
        name.filter(|name| !name.is_empty())
    }
}

/// On a disk that is part of this PC and there now. A network folder or a USB
/// stick can be missing without anything having been uninstalled.
pub(crate) fn on_fixed_disk(path: &str) -> bool {
    const DRIVE_FIXED: u32 = 3;
    let Some(drive) = path.get(..2).filter(|drive| drive.ends_with(':')) else {
        return false;
    };
    let root = wide(&format!("{drive}\\"));
    let kind = unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(PCWSTR(root.as_ptr())) };
    kind == DRIVE_FIXED && std::path::Path::new(&format!("{drive}\\")).exists()
}

/// Launch signature preserves shortcut arguments and working directory.
pub(crate) fn app_identity(path: &str) -> String {
    let normalize = |p: &str| p.replace('\\', "/").to_lowercase();
    let fallback = || serde_json::json!([normalize(path), "", ""]).to_string();
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return fallback();
    }
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let pf: IPersistFile = link.cast()?;
            pf.Load(PCWSTR(wide(path).as_ptr()), STGM_READ)?;
            let mut target = [0u16; 32768];
            let mut args = [0u16; 32768];
            let mut working = [0u16; 32768];
            let mut data = WIN32_FIND_DATAW::default();
            link.GetPath(&mut target, &mut data, 0)?;
            link.GetArguments(&mut args)?;
            link.GetWorkingDirectory(&mut working)?;
            let text = |v: &[u16]| {
                String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())])
            };
            let target = text(&target);
            if target.is_empty() {
                return Ok(fallback());
            }
            Ok(
                serde_json::json!([normalize(&target), text(&args), normalize(&text(&working))])
                    .to_string(),
            )
        })();
        if initialized {
            windows::Win32::System::Com::CoUninitialize();
        }
        result.unwrap_or_else(|_| fallback())
    }
}

/// The executable registered as the default "open" handler for a file
/// extension (".pdf" → full path of the app), via the shell association API.
pub(crate) fn assoc_executable(ext: &str) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE};
    unsafe {
        let w = wide(ext);
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let hr = AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            PCWSTR(w.as_ptr()),
            PCWSTR::null(),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        );
        if hr.is_err() || len == 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if end == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

/// A program's FileDescription from its version resource ("Helium",
/// "Discord"), the name Task Manager shows. None when it has none.
pub(crate) fn file_description(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    if path.is_empty() {
        return None;
    }
    let wpath = wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), None);
        if size == 0 || size > 4 * 1024 * 1024 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(wpath.as_ptr()),
            Some(0),
            size,
            data.as_mut_ptr().cast(),
        )
        .ok()?;
        // The first language/code page the file declares.
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        let query = wide("\\VarFileInfo\\Translation");
        if !VerQueryValueW(
            data.as_ptr().cast(),
            PCWSTR(query.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            || len < 4
        {
            return None;
        }
        let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
        let key = wide(&format!(
            "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
            pair[0], pair[1]
        ));
        if !VerQueryValueW(
            data.as_ptr().cast(),
            PCWSTR(key.as_ptr()),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            || len == 0
        {
            return None;
        }
        let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        let name = String::from_utf16_lossy(&text[..end]).trim().to_string();
        (!name.is_empty()).then_some(name)
    }
}
