//! The clipboard: texts and pictures, and what apps ask to keep out of it.

/// Changes with every copy; 0 when Windows will not say.
pub(crate) fn clipboard_sequence() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

/// Open the clipboard when it is free. Another program can hold it for an instant
/// (a clipboard manager, a remote desktop), so a copy waits for its turn.
unsafe fn open_in_turn() -> bool {
    for wait in [0, 5, 15, 40, 100] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if windows::Win32::System::DataExchange::OpenClipboard(None).is_ok() {
            return true;
        }
    }
    false
}

/// Password managers mark what they copy so clipboard histories leave it
/// alone. Call with the clipboard open.
pub(crate) unsafe fn clipboard_is_off_limits() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    for name in [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("Clipboard Viewer Ignore"),
    ] {
        let format = RegisterClipboardFormatW(name);
        if format != 0 && IsClipboardFormatAvailable(format).is_ok() {
            return true;
        }
    }
    // A DWORD: 0 asks to be kept out of clipboard history.
    let format = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
    if format == 0 || IsClipboardFormatAvailable(format).is_err() {
        return false;
    }
    let Ok(data) = GetClipboardData(format) else {
        return false;
    };
    let memory = HGLOBAL(data.0);
    if GlobalSize(memory) < 4 {
        return false;
    }
    let value = GlobalLock(memory) as *const u32;
    if value.is_null() {
        return false;
    }
    let allowed = value.read_unaligned() != 0;
    let _ = GlobalUnlock(memory);
    !allowed
}

/// The clipboard's plain text for the history: not what its owner asked to
/// keep out of it.
pub(crate) fn clipboard_get_text() -> Option<String> {
    clipboard_text(true)
}
/// The same for the person who pastes it: a password manager only asks that
/// nobody keeps it.
pub(crate) fn clipboard_paste() -> Option<String> {
    clipboard_text(false)
}
fn clipboard_text(to_keep: bool) -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        // Whoever pastes waits for its turn, as whoever copies.
        let open = if to_keep {
            OpenClipboard(None).is_ok()
        } else {
            open_in_turn()
        };
        if !open {
            return None;
        }
        let result = (|| {
            if to_keep && clipboard_is_off_limits() {
                return None;
            }
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            if h.0.is_null() {
                return None;
            }
            let hglobal = HGLOBAL(h.0);
            let size = GlobalSize(hglobal);
            let p = GlobalLock(hglobal) as *const u16;
            if p.is_null() {
                return None; // lock failed, nothing to release
            }
            if size == 0 {
                // The lock DID succeed here, so it has to be released — the
                // combined `p.is_null() || size == 0` guard used to bail out
                // leaving the block locked.
                let _ = GlobalUnlock(hglobal);
                return None;
            }
            // GlobalSize is in bytes; CF_UNICODETEXT is UTF-16 + a NUL terminator.
            let len_u16 = size / 2;
            let slice = std::slice::from_raw_parts(p, len_u16);
            let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            let text = String::from_utf16_lossy(&slice[..end]);
            let _ = GlobalUnlock(hglobal);
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        })();
        let _ = CloseClipboard();
        result
    }
}

/// A copied picture: PNG when the app offers it, else its bitmap.
pub(crate) fn clipboard_get_image() -> Option<crate::clipboard_images::Copied> {
    use crate::clipboard_images::Copied;
    use windows::core::w;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_DIB: u32 = 8;
    const LARGEST: usize = 256 * 1024 * 1024;
    unsafe fn copy_of(format: u32) -> Option<Vec<u8>> {
        IsClipboardFormatAvailable(format).ok()?;
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(memory);
        let from = GlobalLock(memory) as *const u8;
        if from.is_null() {
            return None;
        }
        let bytes =
            (size > 0 && size <= LARGEST).then(|| std::slice::from_raw_parts(from, size).to_vec());
        let _ = GlobalUnlock(memory);
        bytes
    }
    unsafe {
        OpenClipboard(None).ok()?;
        let found = if clipboard_is_off_limits() {
            None
        } else {
            let png = RegisterClipboardFormatW(w!("PNG"));
            copy_of(png)
                .map(Copied::Png)
                .or_else(|| copy_of(CF_DIB).map(Copied::Dib))
        };
        let _ = CloseClipboard();
        found
    }
}

/// Put a picture on the clipboard, as PNG and as a bitmap.
pub(crate) fn set_clipboard_image(png: &[u8]) -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_DIB: u32 = 8;
    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else {
            return false;
        };
        let to = GlobalLock(memory) as *mut u8;
        if to.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, bytes.len());
        let _ = GlobalUnlock(memory);
        // The clipboard owns the memory after a successful set.
        let ok = SetClipboardData(format, Some(HANDLE(memory.0))).is_ok();
        if !ok {
            let _ = GlobalFree(Some(memory));
        }
        ok
    }
    let Some(dib) = crate::clipboard_images::dib_of(png) else {
        return false;
    };
    unsafe {
        if !open_in_turn() {
            return false;
        }
        let _ = EmptyClipboard();
        let as_png = put(RegisterClipboardFormatW(w!("PNG")), png);
        let as_dib = put(CF_DIB, &dib);
        let _ = CloseClipboard();
        as_png || as_dib
    }
}

/// Files are on the clipboard, copied here or in any other program.
pub(crate) fn has_files() -> bool {
    use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
    use windows::Win32::System::Ole::CF_HDROP;
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0.into()).is_ok() }
}

/// They are copied, to be pasted anywhere files are.
pub(crate) fn set_clipboard_files(paths: &[String]) -> bool {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_HDROP;
    use windows::Win32::UI::Shell::DROPFILES;
    if paths.is_empty() {
        return false;
    }
    let head = size_of::<DROPFILES>();
    let mut list: Vec<u16> = Vec::new();
    for path in paths {
        list.extend(path.replace('/', "\\").encode_utf16());
        list.push(0);
    }
    list.push(0);
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, head + list.len() * 2) else {
            return false;
        };
        let to = GlobalLock(memory) as *mut u8;
        if to.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        let about = DROPFILES {
            pFiles: head as u32,
            fWide: true.into(),
            ..Default::default()
        };
        std::ptr::write_unaligned(to.cast::<DROPFILES>(), about);
        std::ptr::copy_nonoverlapping(list.as_ptr().cast::<u8>(), to.add(head), list.len() * 2);
        let _ = GlobalUnlock(memory);
        let mut ok = false;
        if open_in_turn() {
            let _ = EmptyClipboard();
            // The clipboard owns the memory after a successful set.
            ok = SetClipboardData(CF_HDROP.0.into(), Some(HANDLE(memory.0))).is_ok();
            let _ = CloseClipboard();
        }
        if !ok {
            let _ = GlobalFree(Some(memory));
        }
        ok
    }
}

/// The files that are on the clipboard, and whether they were cut.
pub(crate) fn clipboard_files() -> (Vec<String>, bool) {
    use windows::core::w;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::CF_HDROP;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    let mut paths = Vec::new();
    let mut cut = false;
    unsafe {
        if !open_in_turn() {
            return (paths, cut);
        }
        if let Ok(drop) = GetClipboardData(CF_HDROP.0.into()) {
            let drop = HDROP(drop.0);
            for at in 0..DragQueryFileW(drop, u32::MAX, None) {
                let mut buffer = vec![0; DragQueryFileW(drop, at, None) as usize + 1];
                let long = DragQueryFileW(drop, at, Some(&mut buffer)) as usize;
                paths.push(String::from_utf16_lossy(&buffer[..long]));
            }
        }
        if let Ok(how) = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))) {
            let memory = windows::Win32::Foundation::HGLOBAL(how.0);
            let from = GlobalLock(memory) as *const u32;
            if !from.is_null() {
                const MOVE: u32 = 2;
                cut = GlobalSize(memory) >= 4 && from.read_unaligned() & MOVE != 0;
                let _ = GlobalUnlock(memory);
            }
        }
        let _ = CloseClipboard();
    }
    (paths, cut)
}

/// What was cut and is somewhere else now cannot be pasted again.
pub(crate) fn forget_cut_files() {
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard};
    unsafe {
        if has_files() && open_in_turn() {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
    }
}

/// Put plain text on the Windows clipboard (CF_UNICODETEXT).
pub(crate) fn set_clipboard_text(text: &str) -> bool {
    put_text(text, false)
}
/// The same, asking everybody not to keep it: neither Booki nor Windows
/// (Win+V) nor its cloud.
pub(crate) fn set_clipboard_secret(text: &str) -> bool {
    put_text(text, true)
}
fn put_text(text: &str, secret: bool) -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if !open_in_turn() {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(h);
                // The clipboard owns the memory after a successful set.
                ok = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(h.0))).is_ok();
                if !ok {
                    let _ = windows::Win32::Foundation::GlobalFree(Some(h));
                }
            } else {
                let _ = windows::Win32::Foundation::GlobalFree(Some(h));
            }
        }
        if ok && secret {
            keep_out();
        }
        let _ = CloseClipboard();
        ok
    }
}

/// Call with the clipboard open, after what is to be left alone.
unsafe fn keep_out() {
    use windows::core::w;
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{RegisterClipboardFormatW, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    for name in [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ] {
        let format = RegisterClipboardFormatW(name);
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, 4) else {
            continue;
        };
        let at = GlobalLock(memory) as *mut u32;
        if !at.is_null() {
            at.write_unaligned(0);
            let _ = GlobalUnlock(memory);
        }
        if format == 0 || SetClipboardData(format, Some(HANDLE(memory.0))).is_err() {
            let _ = GlobalFree(Some(memory));
        }
    }
}

/// Take a secret off the clipboard once it was handed over, and off the
/// history Windows keeps of it (Win+V). Anything else that is there stays.
pub(crate) fn take_off_clipboard(secret: &str) {
    use windows::ApplicationModel::DataTransfer::{Clipboard, StandardDataFormats};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard};
    if secret.is_empty() {
        return;
    }
    if clipboard_paste().is_some_and(|text| text.contains(secret)) && unsafe { open_in_turn() } {
        unsafe {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
    }
    let clean = || -> windows::core::Result<()> {
        let format = StandardDataFormats::Text()?;
        for item in Clipboard::GetHistoryItemsAsync()?.join()?.Items()? {
            let content = item.Content()?;
            if content.Contains(&format)? {
                let text = content.GetTextAsync()?.join()?.to_string_lossy();
                if text.contains(secret) {
                    Clipboard::DeleteItemFromHistory(&item)?;
                }
            }
        }
        Ok(())
    };
    if let Err(error) = clean() {
        log::info!("Windows' clipboard history was not looked through: {error}");
    }
}

/// What is encrypted with Booki's own key too begins so.
const OWN: &[u8] = b"booki2:";

/// Encrypted for this Windows user, and with a key that only Booki asks for:
/// another program of the same user does not open it by asking Windows.
pub(crate) fn protect_data(data: &[u8]) -> Option<Vec<u8>> {
    let user = windows_dpapi::Scope::User;
    match super::secret::own_key() {
        Some(key) => {
            let shut = windows_dpapi::encrypt_data(data, user, Some(key.as_bytes())).ok()?;
            Some([OWN, &shut].concat())
        }
        None => windows_dpapi::encrypt_data(data, user, None).ok(),
    }
}

pub(crate) fn unprotect_data(data: &[u8]) -> Option<Vec<u8>> {
    let user = windows_dpapi::Scope::User;
    match data.strip_prefix(OWN) {
        Some(shut) => {
            let key = super::secret::own_key()?;
            windows_dpapi::decrypt_data(shut, user, Some(key.as_bytes())).ok()
        }
        None => windows_dpapi::decrypt_data(data, user, None).ok(),
    }
}

#[cfg(test)]
mod shut {
    #[test]
    fn what_is_shut_opens_with_the_key_of_booki_and_not_without() {
        let shut = super::protect_data(b"a private thing").unwrap();
        let body = shut.strip_prefix(super::OWN).expect("with its own key");
        assert!(!shut.windows(7).any(|part| part == b"private"));
        let user = windows_dpapi::Scope::User;
        assert!(windows_dpapi::decrypt_data(body, user, None).is_err());
        assert_eq!(super::unprotect_data(&shut).unwrap(), b"a private thing");
        // What was shut before there was a key is read all the same.
        let old = windows_dpapi::encrypt_data(b"old", user, None).unwrap();
        assert_eq!(super::unprotect_data(&old).unwrap(), b"old");
        // Windows does it with AES of 256 bits (CALG_AES_256).
        let aes = 0x6610_u32.to_le_bytes();
        assert!(body.windows(4).any(|part| part == aes));
    }
}

#[cfg(test)]
mod taken_off {
    #[test]
    fn a_secret_leaves_the_clipboard_and_other_things_stay() {
        let secret = format!("oc_sk_test{}", std::process::id());
        // Another test, or another program, may have it at this moment.
        if !super::set_clipboard_text(&format!("  {secret} ")) {
            return;
        }
        super::take_off_clipboard("something else");
        let there = super::clipboard_get_text().unwrap_or_default();
        super::take_off_clipboard(&secret);
        let now = super::clipboard_get_text().unwrap_or_default();
        assert!(there.contains(&secret), "it was not that one");
        assert!(!now.contains(&secret));
    }
}
