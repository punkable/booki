//! Installed apps: what a shortcut points at, and what a program is called.
use super::*;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

use super::shell_notify::ComApartment;

/// Read a shortcut (.lnk). It opens the file, so ask once and keep the answer.
pub(crate) fn shortcut(path: &str) -> Option<Shortcut> {
    // Longer than MAX_PATH: some programs live deep inside AppData.
    const ROOM: usize = 4096;
    fn text(buffer: &[u16]) -> String {
        let end = buffer.iter().position(|c| *c == 0);
        String::from_utf16_lossy(&buffer[..end.unwrap_or(buffer.len())])
    }
    let _com = ComApartment::new();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
        let mut buffer = vec![0u16; ROOM];
        let mut found = Shortcut::default();
        let mut data = WIN32_FIND_DATAW::default();
        // Windows keeps the target of some to itself; the rest still counts.
        if link.GetPath(&mut buffer, &mut data, 0).is_ok() {
            found.target = text(&buffer);
        }
        if link.GetArguments(&mut buffer).is_ok() {
            found.args = text(&buffer);
        }
        if link.GetWorkingDirectory(&mut buffer).is_ok() {
            found.folder = text(&buffer);
        }
        if let Ok(store) = link.cast::<IPropertyStore>() {
            found.app_id = app_user_model_id(&store);
        }
        Some(found)
    }
}

/// System.AppUserModel.ID (PKEY_AppUserModel_ID).
pub(super) const APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

/// The AppUserModelID kept with a shortcut or a window; "" without one.
pub(super) unsafe fn app_user_model_id(store: &IPropertyStore) -> String {
    store
        .GetValue(&APP_USER_MODEL_ID)
        .map(|value| value.to_string().trim().to_string())
        .unwrap_or_default()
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

/// An app dragged from Windows' list of them says only the name it goes by
/// there: "{…}\appverif.exe", "Some.App_x1!App".
fn listed(name: &str) -> Option<String> {
    let alone = !name.is_empty() && !name.contains(':') && !name.starts_with('\\');
    let path = format!("shell:AppsFolder\\{name}");
    (alone && shell_name(&path).is_some()).then_some(path)
}

/// What is being dragged when it is not files: an app of the Start menu, or
/// the Recycle Bin. As paths Booki can pin.
pub(crate) unsafe fn shell_things(data: &windows::Win32::System::Com::IDataObject) -> Vec<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_DESKTOPABSOLUTEPARSING,
    };
    let items = match SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(data) {
        Ok(items) => items,
        Err(error) => {
            log::debug!("What is dragged is nothing of Windows: {error}");
            return Vec::new();
        }
    };
    let count = items.GetCount().unwrap_or(0).min(64);
    (0..count)
        .filter_map(|at| {
            let name = items
                .GetItemAt(at)
                .ok()?
                .GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)
                .ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0.cast()));
            let path = path?;
            let pin = crate::programs::pinnable(&path).or_else(|| listed(&path));
            if pin.is_none() {
                log::debug!("It cannot be pinned: {path}");
            }
            pin
        })
        .collect()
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

/// On another computer, that may be off: asking for anything there can take
/// many seconds.
pub(crate) fn on_network(path: &str) -> bool {
    const DRIVE_REMOTE: u32 = 4;
    if path.starts_with("\\\\") || path.starts_with("//") {
        return true;
    }
    let Some(drive) = path.get(..2).filter(|drive| drive.ends_with(':')) else {
        return false;
    };
    let root = wide(&format!("{drive}\\"));
    let kind = unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(PCWSTR(root.as_ptr())) };
    kind == DRIVE_REMOTE
}

/// The memory that only this process uses, in bytes: what Task Manager shows.
/// None on a Windows that does not tell (before 10 22H2).
pub(crate) fn private_memory(process: u32) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut told = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let known = K32GetProcessMemoryInfo(handle, (&raw mut told).cast(), size).as_bool();
        let _ = CloseHandle(handle);
        known.then_some(told.PrivateWorkingSetSize as u64)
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;

    #[test]
    fn a_shortcut_says_what_it_opens_how_and_its_id() {
        let file = std::env::temp_dir().join(format!("booki-link-{}.lnk", std::process::id()));
        let path = file.to_string_lossy().into_owned();
        {
            let _com = ComApartment::new();
            unsafe {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetPath(PCWSTR(wide("C:\\Windows\\notepad.exe").as_ptr()))
                    .unwrap();
                link.SetArguments(PCWSTR(wide("--open one").as_ptr()))
                    .unwrap();
                let store: IPropertyStore = link.cast().unwrap();
                store
                    .SetValue(&APP_USER_MODEL_ID, &PROPVARIANT::from("Booki.Test"))
                    .unwrap();
                store.Commit().unwrap();
                let saved: IPersistFile = link.cast().unwrap();
                saved.Save(PCWSTR(wide(&path).as_ptr()), true).unwrap();
            }
        }
        let link = shortcut(&path).unwrap();
        assert_eq!(link.target.to_lowercase(), "c:\\windows\\notepad.exe");
        assert_eq!(link.args, "--open one");
        assert_eq!(link.app_id, "Booki.Test");
        assert_eq!(shortcut_target(&path), Some(link.target));
        let _ = std::fs::remove_file(&file);
        assert_eq!(shortcut(&path), None);
    }

    #[test]
    fn a_window_says_which_app_it_is() {
        use windows::core::w;
        use windows::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
        };
        let _com = ComApartment::new();
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Booki test"),
                WS_POPUP,
                0,
                0,
                8,
                8,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            assert_eq!(window_app_id(hwnd), "");
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).unwrap();
            store
                .SetValue(&APP_USER_MODEL_ID, &PROPVARIANT::from("Booki.Test"))
                .unwrap();
            assert_eq!(window_app_id(hwnd), "Booki.Test");
            store
                .SetValue(&APP_USER_MODEL_ID, &PROPVARIANT::default())
                .unwrap();
            let _ = DestroyWindow(hwnd);
        }
    }
}
