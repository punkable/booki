//! Explorer: folders, the Recycle Bin, moving files, the right-click entries
//! and the wallpaper's colour.
use super::*;
use windows::core::{HSTRING, PCWSTR};

/// Number of items currently in the Recycle Bin (all drives). None on failure.
pub(crate) fn trash_count() -> Option<u64> {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) } {
        Ok(_) => Some(info.i64NumItems as u64),
        Err(_) => None,
    }
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The user's important shell folders (Desktop, Documents, Downloads, Pictures,
/// Videos, Music) resolved through the shell — correct even when redirected
/// (OneDrive, custom locations). Returned as (key, absolute path); the caller
/// localizes the display name from the key.
pub(crate) fn known_folders() -> Vec<(String, String)> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
        FOLDERID_Pictures, FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
    };
    let ids = [
        ("desktop", &FOLDERID_Desktop),
        ("documents", &FOLDERID_Documents),
        ("downloads", &FOLDERID_Downloads),
        ("pictures", &FOLDERID_Pictures),
        ("videos", &FOLDERID_Videos),
        ("music", &FOLDERID_Music),
    ];
    let mut out = Vec::new();
    for (key, id) in ids {
        unsafe {
            if let Ok(pw) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) {
                let s = pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw.0 as _));
                if !s.is_empty() {
                    out.push((key.to_string(), s));
                }
            }
        }
    }
    out
}

/// Install/refresh (or remove) the Explorer right-click "Booki" cascading menu
/// for files (*) and folders (Directory). Per-user (HKCU\Software\Classes), so
/// no admin is needed. `groups` = (id, label) → one "add to group" entry each;
/// labels arrive already localized. The whole key is deleted
/// and rewritten so removed groups can't leave stale entries behind.
pub(crate) fn sync_context_menu(
    enabled: bool,
    exe: &str,
    label_pin: &str,
    group_entries: &[(String, String)],
) -> Result<(), String> {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    unsafe fn set_str(key: HKEY, name: Option<&str>, value: &str) -> Result<(), String> {
        let wname: Vec<u16>;
        let name_ptr = match name {
            Some(n) => {
                wname = wide(n);
                PCWSTR(wname.as_ptr())
            }
            None => PCWSTR::null(),
        };
        let wval = wide(value);
        let bytes = std::slice::from_raw_parts(wval.as_ptr() as *const u8, wval.len() * 2);
        let r = unsafe { RegSetValueExW(key, name_ptr, Some(0), REG_SZ, Some(bytes)) };
        if r.is_err() {
            Err(format!("reg set failed ({r:?})"))
        } else {
            Ok(())
        }
    }
    /// An open registry key, closed when dropped, so an early `?` return can't
    /// leak the handle.
    struct OwnedKey(HKEY);
    impl Drop for OwnedKey {
        fn drop(&mut self) {
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    unsafe fn create(path: &str) -> Result<OwnedKey, String> {
        let wpath = wide(path);
        let mut key = HKEY::default();
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wpath.as_ptr()),
                Some(0),
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        };
        if r.is_err() {
            Err(format!("reg create {path} failed ({r:?})"))
        } else {
            Ok(OwnedKey(key))
        }
    }

    unsafe fn write_menu(
        root: &str,
        exe: &str,
        label_pin: &str,
        group_entries: &[(String, String)],
    ) -> Result<(), String> {
        let key = create(root)?;
        set_str(key.0, Some("MUIVerb"), RUN_VALUE)?;
        set_str(key.0, Some("Icon"), &format!("\"{exe}\""))?;
        // An empty SubCommands + subkeys under shell\ = a cascading menu.
        set_str(key.0, Some("SubCommands"), "")?;
        drop(key);

        // Entries sort alphabetically by key name → numeric prefixes fix order.
        let pin_key = create(&format!("{root}\\shell\\01_pin"))?;
        set_str(pin_key.0, Some("MUIVerb"), label_pin)?;
        drop(pin_key);
        let cmd = create(&format!("{root}\\shell\\01_pin\\command"))?;
        set_str(cmd.0, None, &format!("\"{exe}\" --pin \"%1\""))?;
        drop(cmd);

        for (i, (id, label)) in group_entries.iter().enumerate() {
            let sub = format!("{root}\\shell\\10_{i:02}");
            let gk = create(&sub)?;
            set_str(gk.0, Some("MUIVerb"), label)?;
            drop(gk);
            let gc = create(&format!("{sub}\\command"))?;
            set_str(
                gc.0,
                None,
                &format!("\"{exe}\" --pin-group \"{id}\" \"%1\""),
            )?;
        }
        Ok(())
    }

    let roots =
        ["*", "Directory"].map(|base| format!("Software\\Classes\\{base}\\shell\\{RUN_VALUE}"));
    let delete_all = || {
        for root in &roots {
            let wroot = wide(root);
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wroot.as_ptr())) };
        }
    };
    // Always start clean (also removes the menu when disabling).
    delete_all();
    if !enabled {
        return Ok(());
    }
    for root in &roots {
        if let Err(error) = unsafe { write_menu(root, exe, label_pin, group_entries) } {
            // A half-written cascade shows a broken or empty menu in Explorer;
            // leave no menu at all and let the caller report the error.
            delete_all();
            return Err(error);
        }
    }
    Ok(())
}

/// Windows asked something and the person thought better of it: an answer, and
/// nothing that went wrong. DE_OPCANCELLED, and ERROR_CANCELLED.
fn said_no(code: i32) -> bool {
    matches!(code, 0x75 | 1223)
}

/// To another place of the same disk, and only if nothing is there: Windows
/// itself refuses it, and there is no moment between looking and moving.
pub(crate) fn move_new(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
    let (from, to) = (
        HSTRING::from(from.as_os_str()),
        HSTRING::from(to.as_os_str()),
    );
    unsafe { MoveFileExW(&from, &to, MOVE_FILE_FLAGS(0)) }.map_err(|error| error.message())
}

/// Send files/folders to the Recycle Bin (undoable — NOT a permanent delete).
/// Confirmation happens in Booki's own UI, so the shell dialog is suppressed;
/// but where there is no bin (a USB stick, a network drive) or it does not fit
/// in it, it would be gone for good: then Windows asks before.
pub(crate) fn trash_paths(paths: &[String]) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW,
    };
    if paths.is_empty() {
        return Ok(());
    }
    for p in paths {
        crate::util::check_shell_path(p)?;
    }
    // pFrom is a double-null-terminated list of null-separated paths.
    let mut buf: Vec<u16> = Vec::new();
    for p in paths {
        buf.extend(p.replace('/', "\\").encode_utf16());
        buf.push(0);
    }
    buf.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(buf.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0
            | FOF_NOCONFIRMATION.0
            | FOF_SILENT.0
            | FOF_NOERRORUI.0
            | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    // That question needs a single-threaded apartment, which a worker lacks.
    let _runtime = AudioRuntime::new();
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 && !said_no(code) {
        return Err(format!("could not send to the recycle bin (code {code})"));
    }
    Ok(())
}

/// Empty the Recycle Bin (Booki's UI asks for confirmation first).
pub(crate) fn empty_trash() -> Result<(), String> {
    use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI};
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI,
        )
    }
    .map_err(|e| e.to_string())
}

/// The list of Windows with the programs that open a file, and then it is
/// opened. Until it is answered.
pub(crate) fn open_with(path: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHOpenWithDialog, OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPENASINFO,
    };
    crate::util::check_shell_path(path)?;
    let file = wide(&path.replace('/', "\\"));
    let asked = OPENASINFO {
        pcszFile: PCWSTR(file.as_ptr()),
        oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
        ..Default::default()
    };
    let done = with_com(|| unsafe { SHOpenWithDialog(None, &asked) });
    // Nothing was chosen: that is an answer too.
    let cancelled = windows::Win32::Foundation::ERROR_CANCELLED.to_hresult();
    match done {
        Err(error) if error.code() != cancelled => Err(error.to_string()),
        _ => Ok(()),
    }
}

pub(super) fn with_com<T>(act: impl FnOnce() -> T) -> T {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    let ours = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let out = act();
    if ours {
        unsafe { CoUninitialize() };
    }
    out
}

/// What is on the desktop of the monitor at `area` (left, top, right, bottom).
/// Each monitor can have its own.
pub(crate) fn desktop(area: Option<(i32, i32, i32, i32)>) -> Option<crate::wallpaper::Desktop> {
    use crate::wallpaper::Desktop;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    let text = |raw: windows::core::PWSTR| unsafe {
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as _));
        text
    };
    let picked = with_com(|| unsafe {
        let desktop: IDesktopWallpaper =
            CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let count = desktop.GetMonitorDevicePathCount().ok()?;
        let on = (0..count).find_map(|i| {
            let raw = desktop.GetMonitorDevicePathAt(i).ok()?;
            let rect = desktop.GetMonitorRECT(PCWSTR(raw.0)).ok();
            let name = text(raw);
            let here = rect.map(|r| (r.left, r.top, r.right, r.bottom));
            (area.is_some() && here == area).then_some(name)
        });
        let wanted = on.as_deref().map(wide);
        let monitor = wanted
            .as_ref()
            .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
        let path = desktop.GetWallpaper(monitor).map(text).unwrap_or_default();
        if !path.is_empty() {
            return Some(Desktop::Picture(path));
        }
        let colour = desktop.GetBackgroundColor().ok()?.0;
        Some(Desktop::Plain([
            colour as u8,
            (colour >> 8) as u8,
            (colour >> 16) as u8,
        ]))
    });
    picked.or_else(|| current_wallpaper().map(Desktop::Picture))
}

/// The picture Windows says it uses, whatever the monitor.
fn current_wallpaper() -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut buf = [0u16; 512];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let end = buf.iter().position(|&c| c == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&buf[..end]))
}

/// Have Windows load what it copies files with. The first time since the PC was
/// turned on that takes it some seconds, and whoever pastes would wait for them.
pub(crate) fn ready_to_copy() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            #[cfg(debug_assertions)]
            let how = std::env::var("BOOKI_READY").unwrap_or_default();
            #[cfg(not(debug_assertions))]
            let how = "";
            if how == "no" {
                return;
            }
            let begun = std::time::Instant::now();
            let done = with_com(|| warm(how != "load"));
            let long = begun.elapsed().as_millis();
            log::info!("files: Windows got ready to copy in {long} ms: {done:?}");
        });
    });
}
fn warm(copies: bool) -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{
        FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName, FOF_NOCONFIRMATION,
        FOF_NOERRORUI, FOF_SILENT,
    };
    let quietly = FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI;
    let all: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL) }?;
    unsafe { all.SetOperationFlags(quietly) }?;
    if !copies {
        return Ok(());
    }
    // Something of its own, of one byte, in the folder of what is for a while.
    let own = std::env::temp_dir().join(format!("booki-ready-{}", std::process::id()));
    std::fs::create_dir_all(&own)?;
    let done = std::fs::write(own.join("a"), b"a").map_err(Into::into);
    let done = done.and_then(|()| unsafe {
        let item = |path: &std::path::Path| -> windows::core::Result<IShellItem> {
            let path = wide(&path.to_string_lossy());
            SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)
        };
        let called = wide("b");
        all.CopyItem(
            &item(&own.join("a"))?,
            &item(&own)?,
            PCWSTR(called.as_ptr()),
            None,
        )?;
        all.PerformOperations()
    });
    let _ = std::fs::remove_dir_all(&own);
    done
}

/// Move files/folders into a destination folder via the shell (undoable, shows
/// the native progress/collision dialogs when needed).
pub(crate) fn move_paths(paths: &[String], dest: &str) -> Result<(), String> {
    carry_paths(paths, dest, false)
}

/// Another of each, there. Where it is already, it has another name.
pub(crate) fn copy_paths(paths: &[String], dest: &str) -> Result<(), String> {
    carry_paths(paths, dest, true)
}

fn carry_paths(paths: &[String], dest: &str, copies: bool) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMMKDIR, FOF_RENAMEONCOLLISION, FO_COPY,
        FO_MOVE, SHFILEOPSTRUCTW,
    };
    if paths.is_empty() {
        return Ok(());
    }
    for p in paths {
        crate::util::check_shell_path(p)?;
    }
    crate::util::check_shell_path(dest)?;
    let mut from: Vec<u16> = Vec::new();
    for p in paths {
        from.extend(p.replace('/', "\\").encode_utf16());
        from.push(0);
    }
    from.push(0);
    let mut to: Vec<u16> = dest.replace('/', "\\").encode_utf16().collect();
    to.push(0);
    to.push(0);
    let beside = paths.iter().any(|path| crate::files::is_in(path, dest));
    let renames = if copies && beside {
        FOF_RENAMEONCOLLISION.0
    } else {
        0
    };
    let mut op = SHFILEOPSTRUCTW {
        wFunc: if copies { FO_COPY } else { FO_MOVE },
        pFrom: PCWSTR(from.as_ptr()),
        pTo: PCWSTR(to.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0 | renames) as u16,
        ..Default::default()
    };
    // Its dialogs need a single-threaded apartment, which a worker lacks.
    let _runtime = AudioRuntime::new();
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 && !said_no(code) {
        return Err(format!("could not move or copy (code {code})"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is sent to the bin is in it, and does not wait for an answer where
    /// there is one: the folder of the person is on such a disk.
    #[test]
    fn a_file_goes_to_the_bin_and_is_not_gone() {
        let home = std::env::var("LOCALAPPDATA").unwrap();
        let file = format!("{home}/booki-bin-{}.txt", std::process::id());
        std::fs::write(&file, b"1").unwrap();
        let before = trash_count().unwrap();
        let (tells, hears) = std::sync::mpsc::channel();
        let path = file.clone();
        std::thread::spawn(move || tells.send(trash_paths(&[path])));
        let done = hears.recv_timeout(std::time::Duration::from_secs(20));
        done.expect("it asks nothing").unwrap();
        assert!(!std::path::Path::new(&file).exists());
        assert_eq!(trash_count(), Some(before + 1));
    }
}
