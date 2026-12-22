//! Native Windows integration: extracting app icons and enumerating /
//! activating top-level windows. Implemented with the official `windows` crate
//! (Win32 bindings). Validated to compile against `x86_64-pc-windows-msvc`.

use std::ffi::c_void;
use std::path::Path;

use base64::Engine;
use windows::core::{Interface, BOOL, PCWSTR};
use windows::Win32::Foundation::POINT;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetMonitorInfoW, GetObjectW,
    MonitorFromPoint, MonitorFromWindow, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_ALL, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, FindWindowW, GetAncestor, GetClassNameW, GetForegroundWindow,
    GetIconInfo, GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow,
    ShowWindowAsync, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, HICON, ICONINFO, SW_MINIMIZE, SW_RESTORE,
    WM_CLOSE, WS_EX_TOOLWINDOW,
};

use super::WindowInfo;

// ──────────────────────────── App icons ────────────────────────────

/// Extract the large icon for a file/exe and return it as a base64 PNG data URI.
pub fn app_icon_data_uri(path: &str) -> Option<String> {
    let shell_path = path.replace('/', "\\");
    let png = if shell_path
        .to_ascii_lowercase()
        .starts_with("shell:appsfolder\\")
    {
        unsafe { shell_image_png(&shell_path, 64, windows::Win32::UI::Shell::SIIGBF_ICONONLY) }
    } else {
        unsafe { extract_icon_png(path) }
    }?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{b64}"))
}

/// Resolve a .lnk shortcut to its target path (so we can read the target's icon
/// instead of the shell's shortcut icon, which carries the overlay arrow badge).
unsafe fn resolve_shortcut_target(path: &str) -> Option<String> {
    let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let result = (|| {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        let wpath = wide(path);
        pf.Load(PCWSTR(wpath.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 260];
        let mut fd = WIN32_FIND_DATAW::default();
        link.GetPath(&mut buf, &mut fd, 0u32).ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if end == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..end]))
    })();
    if initialized {
        windows::Win32::System::Com::CoUninitialize();
    }
    result
}

/// Read the shell icon of a single file/exe/folder as PNG. No USEFILEATTRIBUTES,
/// so custom executable icons come through.
unsafe fn icon_png_from(path: &str) -> Option<Vec<u8>> {
    let w = wide(path);
    let mut info = SHFILEINFOW::default();
    let res = SHGetFileInfoW(
        PCWSTR(w.as_ptr()),
        FILE_FLAGS_AND_ATTRIBUTES(0),
        Some(&mut info),
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_LARGEICON,
    );
    if res == 0 || info.hIcon.is_invalid() {
        return None;
    }
    let out = hicon_to_png(info.hIcon);
    let _ = DestroyIcon(info.hIcon);
    out
}

unsafe fn extract_icon_png(path: &str) -> Option<Vec<u8>> {
    // Shortcuts may declare their own icon while pointing at a launcher stub.
    // Preserve that shell identity before falling back to the target executable.
    let is_lnk = path.to_ascii_lowercase().ends_with(".lnk");
    if is_lnk {
        // Ask the shell for the shortcut's declared icon first. The executable
        // target may be an installer/launcher stub or a folder for packaged apps.
        if let Some(png) = shell_image_png(path, 64, windows::Win32::UI::Shell::SIIGBF_ICONONLY) {
            return Some(png);
        }
        if let Some(t) = resolve_shortcut_target(path) {
            if !t.is_empty() {
                if let Some(png) = icon_png_from(&t) {
                    return Some(png);
                }
            }
        }
    }
    icon_png_from(path)
}

unsafe fn hicon_to_png(hicon: HICON) -> Option<Vec<u8>> {
    let mut ii = ICONINFO::default();
    GetIconInfo(hicon, &mut ii).ok()?;
    let color: HBITMAP = ii.hbmColor;
    let mask: HBITMAP = ii.hbmMask;

    let cleanup = || unsafe {
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
    };

    let mut bm = BITMAP::default();
    let got = GetObjectW(
        HGDIOBJ(color.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut c_void),
    );
    if got == 0 {
        cleanup();
        return None;
    }
    let width = bm.bmWidth;
    let height = bm.bmHeight;
    if width <= 0 || height <= 0 {
        cleanup();
        return None;
    }

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // negative => top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let pixel_count = (width * height) as usize;
    let mut buf = vec![0u8; pixel_count * 4];

    let hdc: HDC = CreateCompatibleDC(None);
    let scan = GetDIBits(
        hdc,
        color,
        0,
        height as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(hdc);
    cleanup();

    if scan == 0 {
        return None;
    }

    // Win32 gives us BGRA; PNG wants RGBA.
    let mut has_alpha = false;
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
        if px[3] != 0 {
            has_alpha = true;
        }
    }
    // Some legacy icons carry no alpha channel — treat them as fully opaque.
    if !has_alpha {
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }

    encode_png(width as u32, height as u32, &buf)
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

/// Explorer-grade thumbnail for a file (photos, videos — anything the Shell
/// can preview) via IShellItemImageFactory. Warm requests hit the system
/// thumbnail cache, so they're near-instant. Returns a PNG data URI.
pub fn file_thumbnail(path: &str, size: i32) -> Option<String> {
    use windows::Win32::UI::Shell::{SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_RESIZETOFIT};
    let png = unsafe {
        shell_image_png(
            path,
            size,
            SIIGBF(SIIGBF_RESIZETOFIT.0 | SIIGBF_BIGGERSIZEOK.0),
        )
    }?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{b64}"))
}

unsafe fn shell_image_png(
    path: &str,
    size: i32,
    flags: windows::Win32::UI::Shell::SIIGBF,
) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName};
    let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let result = (|| {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
        let hbmp = item.GetImage(SIZE { cx: size, cy: size }, flags).ok()?;
        let png = hbitmap_png(hbmp);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        png
    })();
    if initialized {
        windows::Win32::System::Com::CoUninitialize();
    }
    result
}

unsafe fn hbitmap_png(hbmp: HBITMAP) -> Option<Vec<u8>> {
    let mut bm = BITMAP::default();
    let got = GetObjectW(
        HGDIOBJ(hbmp.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut c_void),
    );
    if got == 0 {
        return None;
    }
    let (width, height) = (bm.bmWidth, bm.bmHeight);
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // negative => top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (width * height) as usize * 4];
    let hdc: HDC = CreateCompatibleDC(None);
    let scan = GetDIBits(
        hdc,
        hbmp,
        0,
        height as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(hdc);
    if scan == 0 {
        return None;
    }
    // BGRA → RGBA; JPEG-sourced thumbnails often carry a zeroed alpha channel —
    // treat those as fully opaque.
    let mut has_alpha = false;
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
        if px[3] != 0 {
            has_alpha = true;
        }
    }
    if !has_alpha {
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
    } else {
        // Shell bitmaps are premultiplied ARGB; PNG wants straight alpha —
        // un-premultiply or semi-transparent edges render darkened.
        for px in buf.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                for channel in px.iter_mut().take(3) {
                    *channel = ((*channel as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    encode_png(width as u32, height as u32, &buf)
}

/// Changes with every copy; 0 when Windows will not say.
pub fn clipboard_sequence() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

/// Password managers mark what they copy so clipboard histories leave it
/// alone. Call with the clipboard open.
unsafe fn clipboard_is_off_limits() -> bool {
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

/// Read the clipboard's plain text (CF_UNICODETEXT), if any and if its owner
/// did not ask for it to stay out of clipboard histories.
pub fn clipboard_get_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let result = (|| {
            if clipboard_is_off_limits() {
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

/// Resolve a .lnk shortcut to its target path (public wrapper — used to map
/// Recent-folder entries and pinned shortcuts to their real files).
pub fn shortcut_target(path: &str) -> Option<String> {
    unsafe { resolve_shortcut_target(path) }
}

/// Discover packaged Windows apps from the native AppsFolder namespace.
/// No PowerShell process, registry scraping, account or network is needed.
pub fn packaged_apps() -> Vec<(String, String)> {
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

/// Launch signature preserves shortcut arguments and working directory.
pub fn app_identity(path: &str) -> String {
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
pub fn assoc_executable(ext: &str) -> Option<String> {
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

/// Put plain text on the Windows clipboard (CF_UNICODETEXT).
/// A copied picture: PNG when the app offers it, else its bitmap.
pub fn clipboard_get_image() -> Option<crate::clipboard_images::Copied> {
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
pub fn set_clipboard_image(png: &[u8]) -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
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
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let as_png = put(RegisterClipboardFormatW(w!("PNG")), png);
        let as_dib = put(CF_DIB, &dib);
        let _ = CloseClipboard();
        as_png || as_dib
    }
}

pub fn set_clipboard_text(text: &str) -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if OpenClipboard(None).is_err() {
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
        let _ = CloseClipboard();
        ok
    }
}

// ─────────────────────── Window enumeration ────────────────────────

unsafe fn is_application_window(hwnd: HWND) -> bool {
    IsWindowVisible(hwnd).as_bool()
        && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
        && GetWindow(hwnd, GW_OWNER).unwrap_or_default().is_invalid()
}

/// Enumerate only recognized agents. Never fetch a window title here.
/// A process with several windows needs a single image-path query per scan.
pub fn agent_windows() -> Vec<(&'static str, isize)> {
    #[derive(Default)]
    struct Scan {
        by_pid: std::collections::HashMap<u32, Option<&'static str>>,
        rows: Vec<(&'static str, isize)>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        if !is_application_window(hwnd) || GetWindowTextLengthW(hwnd) <= 0 {
            return TRUE;
        }
        let scan = &mut *(param.0 as *mut Scan);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let id = scan.by_pid.entry(pid).or_insert_with(|| {
            process_image_path(pid)
                .as_deref()
                .and_then(crate::agent_windows::provider)
        });
        if let Some(provider) = *id {
            scan.rows.push((provider, hwnd.0 as isize));
        }
        TRUE
    }
    let mut scan = Scan::default();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut scan as *mut _ as isize));
    }
    // Z-order changes on activation. Keep picker numbers stable while the
    // same windows are alive.
    scan.rows.sort_unstable();
    scan.rows
}

/// List visible, top-level application windows (skips tool/owned windows).
pub fn list_windows() -> Vec<WindowInfo> {
    let mut out: Vec<WindowInfo> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<WindowInfo>);

    if !is_application_window(hwnd) {
        return TRUE;
    }

    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return TRUE;
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, &mut buf);
    if copied <= 0 {
        return TRUE;
    }
    let title = String::from_utf16_lossy(&buf[..copied as usize]);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    out.push(WindowInfo {
        hwnd: hwnd.0 as isize,
        title,
        exe: process_image_path(pid).unwrap_or_default(),
    });
    TRUE
}

/// Full image path of a process id, lowercased. Uses the limited-information
/// query right so it works without elevation for most user processes.
unsafe fn process_image_path(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_FORMAT(0),
        windows::core::PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(handle);
    if ok && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    } else {
        None
    }
}

/// Number of items currently in the Recycle Bin (all drives). None on failure.
pub fn trash_count() -> Option<u64> {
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

/// Minimum visible tray thickness (px) before we treat an auto-hide taskbar as
/// "shown". Windows keeps a ~1–2 px peek when the bar is hidden; anything larger
/// means the user has revealed it and the dock/notch must rise with it.
const TASKBAR_VISIBLE_MIN_PX: i32 = 8;

/// Work area (screen minus the taskbar) of the monitor containing a point,
/// as (left, top, width, height). Used to keep the dock off the taskbar.
///
/// When the taskbar is set to auto-hide, Windows leaves `rcWork` equal to the
/// full monitor even while the bar is temporarily revealed. We also inset by
/// any *visible* `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` overlapping this
/// monitor so the dock and notch sit just above (or beside) the revealed bar
/// and slide back to the edge when it hides again. Windhawk mods that change
/// taskbar height are covered because we read the live tray HWND rect.
pub fn work_area(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    work_area_ex(x, y, true)
}

/// Like [`work_area`], but `follow_visible_tray` can disable the live tray
/// inset (useful when the user prefers a fixed screen-edge anchor).
pub fn work_area_ex(x: i32, y: i32, follow_visible_tray: bool) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return None;
        }
        let mut work = mi.rcWork;
        if follow_visible_tray {
            inset_visible_taskbars(&mut work, &mi.rcMonitor, hmon);
        }
        Some((
            work.left,
            work.top,
            (work.right - work.left).max(0),
            (work.bottom - work.top).max(0),
        ))
    }
}

/// True when the Windows taskbar is in auto-hide mode (any edge). Used to poll
/// work-area changes faster while the bar can slide over the screen without
/// changing `rcWork`.
pub fn taskbar_autohide() -> bool {
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    unsafe {
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut data) as u32;
        (state & ABS_AUTOHIDE) != 0
    }
}

/// Shrink `work` so it stays clear of any currently visible taskbar band on
/// this monitor. Idempotent when the taskbar is always-visible (`rcWork`
/// already excludes it) and a no-op while an auto-hide bar is fully tucked away.
unsafe fn inset_visible_taskbars(work: &mut RECT, monitor: &RECT, hmon: HMONITOR) {
    for tray in tray_hwnds() {
        apply_tray_inset(work, monitor, hmon, tray);
    }
}

unsafe fn tray_hwnds() -> Vec<HWND> {
    let mut out = Vec::new();
    // Primary taskbar.
    let primary = wide("Shell_TrayWnd");
    if let Ok(hwnd) = FindWindowW(PCWSTR(primary.as_ptr()), PCWSTR::null()) {
        if !hwnd.0.is_null() {
            out.push(hwnd);
        }
    }
    // Secondary taskbars (multi-monitor). Enumerate by class — FindWindow only
    // returns the first match.
    let _ = EnumWindows(
        Some(enum_secondary_tray_proc),
        LPARAM(&mut out as *mut Vec<HWND> as isize),
    );
    out
}

unsafe extern "system" fn enum_secondary_tray_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    if n <= 0 {
        return TRUE;
    }
    let class = String::from_utf16_lossy(&buf[..n as usize]);
    if class == "Shell_SecondaryTrayWnd" {
        out.push(hwnd);
    }
    TRUE
}

unsafe fn apply_tray_inset(work: &mut RECT, monitor: &RECT, hmon: HMONITOR, tray: HWND) {
    // Prefer the tray's assigned monitor; fall back to the center point if the
    // shell reports null (rare during DPI/monitor transitions).
    let mut on_monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTONULL) == hmon;
    let mut wr = RECT::default();
    if GetWindowRect(tray, &mut wr).is_err() {
        return;
    }
    if !on_monitor {
        let cx = (wr.left + wr.right) / 2;
        let cy = (wr.top + wr.bottom) / 2;
        on_monitor = MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONULL) == hmon;
    }
    if !on_monitor {
        return;
    }

    // Visible intersection of the tray with this monitor.
    let ol = wr.left.max(monitor.left);
    let ot = wr.top.max(monitor.top);
    let or = wr.right.min(monitor.right);
    let ob = wr.bottom.min(monitor.bottom);
    if or <= ol || ob <= ot {
        return;
    }
    let tw = or - ol;
    let th = ob - ot;
    let mw = (monitor.right - monitor.left).max(1);
    let mh = (monitor.bottom - monitor.top).max(1);

    // Horizontal taskbar (top or bottom): spans most of the monitor width.
    if th >= TASKBAR_VISIBLE_MIN_PX && tw * 2 >= mw {
        let from_bottom = monitor.bottom - ot;
        let from_top = ob - monitor.top;
        if from_bottom <= from_top {
            work.bottom = work.bottom.min(ot);
        } else {
            work.top = work.top.max(ob);
        }
        return;
    }

    // Vertical taskbar (left or right): spans most of the monitor height.
    if tw >= TASKBAR_VISIBLE_MIN_PX && th * 2 >= mh {
        let from_left = or - monitor.left;
        let from_right = monitor.right - ol;
        if from_left <= from_right {
            work.left = work.left.max(or);
        } else {
            work.right = work.right.min(ol);
        }
    }
}

/// The desktop, the taskbar, and the Alt-Tab / Task View / Snap-layout
/// overlays. The overlays are borderless, cover the whole monitor and come to
/// the front for a moment while switching apps: never a maximized or a
/// fullscreen app.
fn is_shell_class(class: &str) -> bool {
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

unsafe fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The window the person is working in. A browser's menu, extension flyout or
/// download bubble is its own popup in front of the browser; taking it for the
/// app made Booki think the maximized browser was gone (#145). Stops at an
/// owner that is hidden or minimized: some toolkits own every real window
/// through an invisible one.
fn foreground_app() -> HWND {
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

/// The foreground window is a movie, a player, or a streaming page.
/// Windowed YouTube counts: the title is enough, the window need not be
/// maximized. Spotify and a document do not.
pub fn foreground_is_video() -> bool {
    let hwnd = foreground_app();
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let path = unsafe { process_image_path(pid) }.unwrap_or_default();
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    looks_like_video(&window_title(hwnd).to_lowercase(), exe)
}

/// Only identify the foreground capture UI; never read captured content.
pub fn foreground_is_capture() -> bool {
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

fn window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }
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

fn looks_like_code(exe: &str) -> bool {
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
pub fn foreground_exe() -> String {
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
pub fn foreground_place(notch: isize) -> &'static str {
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

/// The foreground app is one you write code in. Used so the notch prefers an
/// agent over music. The window title is not read.
pub fn foreground_is_code() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let path = unsafe { process_image_path(pid) }.unwrap_or_default();
    looks_like_code(path.rsplit(['\\', '/']).next().unwrap_or(""))
}

/// A real desktop foreground, as opposed to a gap while switching apps.
pub fn desktop_foreground() -> bool {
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
pub fn foreground_occludes(dl: i32, dt: i32, dr: i32, db: i32, self_hwnd: isize) -> bool {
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
pub fn foreground_maximized_on(notch: isize) -> bool {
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

/// True when the cursor is within `pad` physical px of the window's rect,
/// visible or not. Lets a notch that stepped aside come back on approach.
pub fn cursor_near_window(hwnd: isize, pad: i32) -> bool {
    cursor_distance(hwnd).is_some_and(|distance| distance <= pad)
}

pub fn cursor_distance(hwnd: isize) -> Option<i32> {
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    let mut r = RECT::default();
    unsafe {
        GetCursorPos(&mut p).ok()?;
        GetWindowRect(HWND(hwnd as *mut c_void), &mut r).ok()?;
    }
    Some(
        0.max(r.left - p.x)
            .max(p.x - r.right)
            .max(r.top - p.y)
            .max(p.y - r.bottom),
    )
}

/// True if a fullscreen game / movie / presentation is running — so Booki can get
/// completely out of the way (e.g. not cover subtitles or a game).
/// Like `is_fullscreen`, but only for the monitor `dock` is on (0 = any): a
/// game on another screen must not black out the dock.
pub fn is_fullscreen_on(dock: isize) -> bool {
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

/// Hide a window from screen capture / recording (Discord, OBS, Teams, the Snip
/// tool…). WDA_EXCLUDEFROMCAPTURE (Win10 2004+) makes the window render normally
/// on screen but appear blank/absent to any capture — so Booki never shows up as
/// a shareable window and never covers what you're actually sharing.
pub fn set_capture_visible(hwnd: isize, visible: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let handle = HWND(hwnd as *mut c_void);
    let affinity = if visible {
        WDA_NONE
    } else {
        WDA_EXCLUDEFROMCAPTURE
    };
    unsafe {
        let _ = SetWindowDisplayAffinity(handle, affinity);
    }
}

pub fn protect_data(data: &[u8]) -> Option<Vec<u8>> {
    windows_dpapi::encrypt_data(data, windows_dpapi::Scope::User, None).ok()
}

pub fn unprotect_data(data: &[u8]) -> Option<Vec<u8>> {
    windows_dpapi::decrypt_data(data, windows_dpapi::Scope::User, None).ok()
}

/// Ask a window to close, exactly like its title-bar X: the app can still
/// prompt to save. Posted, so a busy app never blocks the dock.
pub fn close_window(hwnd: isize) -> bool {
    unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut c_void)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        )
        .is_ok()
    }
}

/// Bring a window to the foreground, restoring it if minimized.
pub fn focus_window(hwnd: isize) -> bool {
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        if IsIconic(handle).as_bool() {
            let _ = ShowWindowAsync(handle, SW_RESTORE);
        }
        SetForegroundWindow(handle).as_bool()
    }
}

/// A dock click on an app's only window: when that window is already the one
/// in front (the last foreground window outside Booki, or a dialog it owns),
/// minimize it like the taskbar does; otherwise bring it forward. Returns true
/// when it minimized.
pub fn toggle_window(hwnd: isize) -> bool {
    use std::sync::atomic::Ordering;
    let front = super::system_events::LAST_FOREGROUND.load(Ordering::Relaxed);
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let owner = GetAncestor(HWND(front as *mut c_void), GA_ROOTOWNER);
        let in_front = front != 0 && (front == hwnd || owner.0 as isize == hwnd);
        if in_front && IsWindowVisible(handle).as_bool() && !IsIconic(handle).as_bool() {
            let _ = ShowWindowAsync(handle, SW_MINIMIZE);
            super::system_events::LAST_FOREGROUND.store(0, Ordering::Relaxed);
            return true;
        }
    }
    focus_window(hwnd);
    false
}

// ──────────────────────────── Autostart ────────────────────────────
// Written straight to HKCU\...\Run (the classic per-user startup list) so the
// state is deterministic and verifiable — no plugin between us and the registry.

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = env!("BOOKI_RUN");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Task Manager's Startup apps page keeps its own on/off switch for each Run
/// entry here, as a binary value named like the entry. The first byte is even
/// when enabled (02) and odd when the user turned it off (03).
const STARTUP_APPROVED_KEY: &str =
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
fn write_startup_approved(enabled: bool) -> Result<(), String> {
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
pub fn set_autostart(enabled: bool, exe: &str) -> Result<(), String> {
    write_run_value(enabled, exe)?;
    write_startup_approved(enabled)
}

/// Point an existing autostart entry at this exe (after a move or reinstall)
/// without overriding the user: when they turned Booki off in Task Manager,
/// nothing is written.
pub fn repair_autostart(exe: &str) -> Result<(), String> {
    if autostart_disabled_by_user() {
        return Ok(());
    }
    write_run_value(true, exe)
}

fn write_run_value(enabled: bool, exe: &str) -> Result<(), String> {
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

/// The user's important shell folders (Desktop, Documents, Downloads, Pictures,
/// Videos, Music) resolved through the shell — correct even when redirected
/// (OneDrive, custom locations). Returned as (key, absolute path); the frontend
/// localizes the display name from the key.
pub fn known_folders() -> Vec<(String, String)> {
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

/// Below-normal CPU priority while Windows signs in, normal afterwards.
pub fn set_background_priority(on: bool) {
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

/// Atomically resize + move a window in one SetWindowPos call (no intermediate
/// resized-but-not-yet-moved frame — that intermediate paint was the dock's
/// "blink" whenever a flyout or menu grew/shrank the window).
pub fn move_window(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let _ = SetWindowPos(handle, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Put a topmost window back on top of the topmost band without ever leaving
/// it. Toggling always-on-top off and on (the only way to make the window
/// layer re-apply it) dropped the window into the normal band for a moment,
/// so the dock blinked behind the active app every few seconds.
pub fn raise_topmost(hwnd: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    };
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        let _ = SetWindowPos(
            handle,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

/// Is the OS cursor inside any of the given window-relative CSS-px rects?
/// `all` short-circuits to "the whole window is interactive" (used during
/// internal drags and the edge-move overlay). Returns None while the window
/// is hidden so the watcher can idle.
pub fn cursor_in_rects(hwnd: isize, rects: &[(f64, f64, f64, f64)], all: bool) -> Option<bool> {
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let handle = HWND(hwnd as *mut c_void);
    unsafe {
        if !IsWindowVisible(handle).as_bool() {
            return None;
        }
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_err() {
            return None;
        }
        let mut wr = RECT::default();
        if GetWindowRect(handle, &mut wr).is_err() {
            return None;
        }
        if p.x < wr.left || p.x >= wr.right || p.y < wr.top || p.y >= wr.bottom {
            return Some(false);
        }
        if all {
            return Some(true);
        }
        let dpi = GetDpiForWindow(handle);
        let dpr = if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 };
        let cx = (p.x - wr.left) as f64 / dpr;
        let cy = (p.y - wr.top) as f64 / dpr;
        Some(
            rects
                .iter()
                .any(|&(x, y, w, h)| cx >= x && cx < x + w && cy >= y && cy < y + h),
        )
    }
}

/// Install/refresh (or remove) the Explorer right-click "Booki" cascading menu
/// for files (*) and folders (Directory). Per-user (HKCU\Software\Classes), so
/// no admin is needed. `groups` = (id, label) → one "add to group" entry each;
/// labels arrive already localized from the frontend. The whole key is deleted
/// and rewritten so removed groups can't leave stale entries behind.
pub fn sync_context_menu(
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

/// True when the "start with Windows" entry exists and the user has not
/// turned it off in Task Manager.
pub fn get_autostart() -> bool {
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
pub fn quiet_update_supported() -> bool {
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

// ──────────────────────────── Recycle bin ────────────────────────────

/// Send files/folders to the Recycle Bin (undoable — NOT a permanent delete).
/// Confirmation happens in Booki's own UI, so the shell dialog is suppressed.
pub fn trash_paths(paths: &[String]) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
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
        buf.extend(p.encode_utf16());
        buf.push(0);
    }
    buf.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(buf.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0) as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 {
        Err(format!("could not send to the recycle bin (code {code})"))
    } else if op.fAnyOperationsAborted.as_bool() {
        Err("the operation was aborted".into())
    } else {
        Ok(())
    }
}

/// True when the Recycle Bin (across all drives) has no items.
pub fn trash_is_empty() -> bool {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) } {
        Ok(()) => info.i64NumItems == 0,
        Err(_) => true,
    }
}

/// Empty the Recycle Bin (Booki's UI asks for confirmation first).
pub fn empty_trash() -> Result<(), String> {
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

// ─────────────────────── Wallpaper accent ───────────────────────

/// Derive an accent color from the current desktop wallpaper: average of the
/// most vivid (saturated × bright) pixels of a small thumbnail.
pub fn wallpaper_accent() -> Option<String> {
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
    let path = String::from_utf16_lossy(&buf[..end]);
    if path.is_empty() {
        return None;
    }
    let img = image::open(&path).ok()?.thumbnail(64, 64).to_rgba8();
    let mut scored: Vec<(f32, [u8; 3])> = img
        .pixels()
        .map(|p| {
            let [r, g, b, _] = p.0;
            let mx = r.max(g).max(b) as f32;
            let mn = r.min(g).min(b) as f32;
            let sat = if mx == 0.0 { 0.0 } else { (mx - mn) / mx };
            (sat * (mx / 255.0), [r, g, b])
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let take = (scored.len() / 10).max(1);
    let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
    for (_, px) in scored.iter().take(take) {
        r += px[0] as u32;
        g += px[1] as u32;
        b += px[2] as u32;
    }
    let n = take as u32;
    Some(format!("#{:02x}{:02x}{:02x}", r / n, g / n, b / n))
}

// ─────────────────────── Now playing (system media) ───────────────────────

/// Snapshot of whatever the system media session is playing (Spotify, browser…).
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Album art as a data URI, when the source exposes one.
    pub thumb: Option<String>,
    /// Playback position and track length in milliseconds, when the source
    /// publishes a timeline (many browsers and some players do not).
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    /// The player accepts a new position from outside.
    pub can_seek: bool,
    /// App that owns the session (AppUserModelID, lowercased), to match a pinned app.
    pub source: String,
}

// Each query owns only its initialization reference; borrowed apartments remain intact.
struct MediaRuntime(bool);
impl MediaRuntime {
    fn new() -> Self {
        use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
        Self(unsafe { RoInitialize(RO_INIT_MULTITHREADED).is_ok() })
    }
}
impl Drop for MediaRuntime {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::WinRT::RoUninitialize();
            }
        }
    }
}

/// Whether Windows lets Booki read the notification centre. `ask` requests it.
pub fn notice_access(ask: bool) -> &'static str {
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus as Access,
    };
    let _runtime = MediaRuntime::new();
    let Ok(listener) = UserNotificationListener::Current() else {
        return "unavailable";
    };
    let status = if ask {
        listener.RequestAccessAsync().and_then(|op| op.join())
    } else {
        listener.GetAccessStatus()
    };
    match status {
        Ok(Access::Allowed) => "allowed",
        Ok(_) => "denied",
        Err(_) => "unavailable",
    }
}

/// The notifications in Windows' notification centre; None without permission.
pub fn notice_list() -> Option<Vec<crate::app_notices::Notice>> {
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus,
    };
    use windows::UI::Notifications::{
        KnownNotificationBindings, NotificationKinds, UserNotification,
    };
    fn read(item: &UserNotification) -> windows::core::Result<crate::app_notices::Notice> {
        let app = item.AppInfo()?;
        let texts = item
            .Notification()?
            .Visual()?
            .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?
            .GetTextElements()?;
        let mut lines = Vec::new();
        for text in texts {
            lines.push(text.Text()?.to_string());
        }
        let mut lines = lines.into_iter().filter(|line| !line.trim().is_empty());
        Ok(crate::app_notices::Notice {
            id: item.Id()?,
            app_id: app.AppUserModelId()?.to_string(),
            app: app.DisplayInfo()?.DisplayName()?.to_string(),
            title: lines.next().unwrap_or_default(),
            body: lines.collect::<Vec<_>>().join(" "),
        })
    }
    let _runtime = MediaRuntime::new();
    let listener = UserNotificationListener::Current().ok()?;
    if listener.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
        return None;
    }
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .ok()?
        .join()
        .ok()?;
    // One that cannot be read (its app was just removed) does not hide the rest.
    Some(
        list.into_iter()
            .filter_map(|item| read(&item).ok())
            .collect(),
    )
}

pub fn notice_remove(id: u32) {
    let _runtime = MediaRuntime::new();
    let _ = windows::UI::Notifications::Management::UserNotificationListener::Current()
        .and_then(|listener| listener.RemoveNotification(id));
}

fn media_session() -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .join()
        .ok()?;
    mgr.GetCurrentSession().ok()
}

/// Position and length of the current track. The source reports its position
/// only now and then, so a playing track is advanced by the time elapsed
/// since that report.
fn media_timeline(
    session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession,
    playing: bool,
) -> (Option<u64>, Option<u64>) {
    let Ok(tl) = session.GetTimelineProperties() else {
        return (None, None);
    };
    let ticks = |d: windows::Foundation::TimeSpan| (d.Duration.max(0) / 10_000) as u64;
    let start = tl.StartTime().map(ticks).unwrap_or(0);
    let end = tl.EndTime().map(ticks).unwrap_or(0);
    let duration = end.saturating_sub(start);
    if duration < 1_000 {
        return (None, None);
    }
    let mut position = tl.Position().map(ticks).unwrap_or(0).saturating_sub(start);
    if playing {
        // DateTime counts 100 ns ticks since 1601-01-01.
        const UNIX_TO_1601: i64 = 116_444_736_000_000_000;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64 / 100 + UNIX_TO_1601)
            .unwrap_or(0);
        if let Ok(updated) = tl.LastUpdatedTime() {
            if updated.UniversalTime > 0 && now > updated.UniversalTime {
                position += ((now - updated.UniversalTime) / 10_000) as u64;
            }
        }
    }
    (Some(position.min(duration)), Some(duration))
}

/// `want_cover(title, artist)` decides whether this track's cover is loaded.
pub fn media_now_playing(want_cover: &dyn Fn(&str, &str) -> bool) -> Option<MediaSnapshot> {
    let _runtime = MediaRuntime::new();
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    use windows::Storage::Streams::DataReader;
    let session = media_session()?;
    let info = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = info.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = info.Artist().map(|s| s.to_string()).unwrap_or_default();
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    let playback = session.GetPlaybackInfo().ok();
    let playing = playback
        .as_ref()
        .and_then(|p| p.PlaybackStatus().ok())
        .is_some_and(|s| s == Status::Playing);
    let can_seek = playback
        .and_then(|p| p.Controls().ok())
        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
        .unwrap_or(false);
    let thumb = (|| {
        if !want_cover(&title, &artist) {
            return None;
        }
        let stream = info.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().unwrap_or(0);
        if size > 2_000_000 {
            return None; // unreasonably big for album art
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        // Some sources (e.g. browser tabs) report Size()==0 — ask for a chunk
        // and read whatever actually arrived.
        let want: u32 = if size == 0 { 500_000 } else { size as u32 };
        reader.LoadAsync(want).ok()?.join().ok()?;
        let got = reader.UnconsumedBufferLength().ok()? as usize;
        if got == 0 {
            return None;
        }
        let mut bytes = vec![0u8; got];
        reader.ReadBytes(&mut bytes).ok()?;
        let mime = if bytes.starts_with(&[0x89, b'P']) {
            "png"
        } else {
            "jpeg"
        };
        Some(format!(
            "data:image/{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ))
    })();
    let (position_ms, duration_ms) = media_timeline(&session, playing);
    let source = session
        .SourceAppUserModelId()
        .map(|s| s.to_string().to_lowercase())
        .unwrap_or_default();
    Some(MediaSnapshot {
        title,
        artist,
        playing,
        thumb,
        position_ms,
        duration_ms,
        can_seek: can_seek && duration_ms.is_some(),
        source,
    })
}

/// The Bluetooth radio's state (Some(true) = on), switching it first when
/// `set` asks to. None when the PC has no Bluetooth radio.
pub fn bluetooth_radio(set: Option<bool>) -> Option<bool> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let _runtime = MediaRuntime::new();
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    let radio = radios
        .into_iter()
        .find(|r| r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth))?;
    if let Some(on) = set {
        let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
        let state = if on { RadioState::On } else { RadioState::Off };
        let _ = radio.SetStateAsync(state).and_then(|op| op.join());
    }
    radio.State().ok().map(|s| s == RadioState::On)
}

/// Toggle play/pause on the current system media session.
pub fn media_toggle() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TryTogglePlayPauseAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

/// Move the current track to `position_ms` from its start.
pub fn media_seek(position_ms: u64) -> bool {
    let _runtime = MediaRuntime::new();
    let Some(session) = media_session() else {
        return false;
    };
    let Ok(timeline) = session.GetTimelineProperties() else {
        return false;
    };
    let ticks = |span: windows::core::Result<windows::Foundation::TimeSpan>| {
        span.map(|s| s.Duration.max(0)).unwrap_or(0)
    };
    let (start, end) = (ticks(timeline.StartTime()), ticks(timeline.EndTime()));
    // 100 ns ticks, counted from where the track's own timeline starts.
    let wanted = start.saturating_add((position_ms as i64).saturating_mul(10_000));
    session
        .TryChangePlaybackPositionAsync(wanted.clamp(start, end.max(start)))
        .and_then(|op| op.join())
        .unwrap_or(false)
}

/// Skip to the next track on the current system media session.
pub fn media_next() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TrySkipNextAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

/// Skip to the previous track on the current system media session.
pub fn media_prev() -> bool {
    let _runtime = MediaRuntime::new();
    media_session()
        .and_then(|s| s.TrySkipPreviousAsync().ok())
        .and_then(|op| op.join().ok())
        .unwrap_or(false)
}

/// Move files/folders into a destination folder via the shell (undoable, shows
/// the native progress/collision dialogs when needed).
pub fn move_paths(paths: &[String], dest: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMMKDIR, FO_MOVE, SHFILEOPSTRUCTW,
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
        from.extend(p.encode_utf16());
        from.push(0);
    }
    from.push(0);
    let mut to: Vec<u16> = dest.encode_utf16().collect();
    to.push(0);
    to.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_MOVE,
        pFrom: PCWSTR(from.as_ptr()),
        pTo: PCWSTR(to.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMMKDIR.0) as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 {
        Err(format!("could not move (code {code})"))
    } else if op.fAnyOperationsAborted.as_bool() {
        Err("the move was cancelled".into())
    } else {
        Ok(())
    }
}

// ──────────────────────── System volume (Core Audio) ────────────────────────

struct AudioRuntime(bool);
impl AudioRuntime {
    fn new() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() })
    }
}
impl Drop for AudioRuntime {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

/// Default render endpoint. The caller keeps AudioRuntime alive through the operation.
fn endpoint_volume() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())
    }
}

/// Master volume as (percent 0–100, muted).
pub fn volume_get() -> Result<(u32, bool), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let vol = endpoint_volume()?;
        let level = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        Ok(((level * 100.0).round() as u32, muted))
    }
}

pub fn volume_set(pct: u32) -> Result<(), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let vol = endpoint_volume()?;
        vol.SetMasterVolumeLevelScalar(pct.min(100) as f32 / 100.0, std::ptr::null())
            .map_err(|e| e.to_string())?;
        // Nudging the volume up while muted should be audible right away.
        if pct > 0 {
            let _ = vol.SetMute(false, std::ptr::null());
        }
        Ok(())
    }
}

/// Toggle mute; returns the NEW muted state.
pub fn volume_mute_toggle() -> Result<bool, String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let vol = endpoint_volume()?;
        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        vol.SetMute(!muted, std::ptr::null())
            .map_err(|e| e.to_string())?;
        Ok(!muted)
    }
}

/// Mixer edits keep the requested mute state throughout a level change.
/// The ordinary wheel command still unmutes, like Windows' volume keys.
pub fn volume_set_state(pct: u32, muted: bool) -> Result<(), String> {
    let _runtime = AudioRuntime::new();
    unsafe {
        let volume = endpoint_volume()?;
        if muted {
            volume
                .SetMute(true, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        volume
            .SetMasterVolumeLevelScalar(pct.min(100) as f32 / 100.0, std::ptr::null())
            .map_err(|e| e.to_string())?;
        if !muted {
            volume
                .SetMute(false, std::ptr::null())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// A program's FileDescription from its version resource ("Helium",
/// "Discord"), the name Task Manager shows. None when it has none.
pub(super) fn file_description(path: &str) -> Option<String> {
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

/// Core Audio sessions on the default output. The instance identifier (not
/// just the PID) distinguishes multiple sessions owned by the same app.
pub fn app_volumes() -> Result<Vec<super::AppVolume>, String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let _runtime = AudioRuntime::new();
    unsafe {
        let sessions = audio_sessions()?;
        let mut result = Vec::new();
        for i in 0..sessions.GetCount().map_err(|e| e.to_string())?.min(256) {
            let Ok(session) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control) = session.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(volume) = session.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let pid = control.GetProcessId().unwrap_or(0);
            let Ok(id) = control.GetSessionInstanceIdentifier() else {
                continue;
            };
            let key = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            if key.is_empty() {
                continue;
            }
            let path = process_image_path(pid).unwrap_or_default();
            // The name people know: the session's own, else the program's
            // description (what Task Manager shows), else its file name. Many
            // Chromium browsers ship as chrome.exe, so the file name alone
            // called Helium or Brave "chrome".
            let session_name = control
                .GetDisplayName()
                .ok()
                .map(|n| {
                    let text = n.to_string().unwrap_or_default();
                    windows::Win32::System::Com::CoTaskMemFree(Some(n.0.cast()));
                    text
                })
                .filter(|n| !n.is_empty() && !n.starts_with('@'));
            let name = session_name
                .or_else(|| file_description(&path))
                .or_else(|| {
                    std::path::Path::new(&path)
                        .file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| {
                    if pid == 0 {
                        "Windows".into()
                    } else {
                        format!("PID {pid}")
                    }
                });
            result.push(super::AppVolume {
                id: key,
                name,
                path,
                percent: (volume.GetMasterVolume().unwrap_or(0.0) * 100.0).round() as u32,
                muted: volume.GetMute().map(|v| v.as_bool()).unwrap_or(false),
            });
        }
        result.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(result)
    }
}

unsafe fn audio_sessions() -> Result<windows::Win32::Media::Audio::IAudioSessionEnumerator, String>
{
    use windows::Win32::Media::Audio::IAudioSessionManager2;
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|e| e.to_string())?;
    let manager = device
        .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
        .map_err(|e| e.to_string())?;
    manager.GetSessionEnumerator().map_err(|e| e.to_string())
}

pub fn app_volume_set(id: &str, percent: u32, muted: bool) -> Result<(), String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let _runtime = AudioRuntime::new();
    unsafe {
        let sessions = audio_sessions()?;
        for i in 0..sessions.GetCount().map_err(|e| e.to_string())?.min(256) {
            let session = sessions.GetSession(i).map_err(|e| e.to_string())?;
            let control = session
                .cast::<IAudioSessionControl2>()
                .map_err(|e| e.to_string())?;
            let key = control
                .GetSessionInstanceIdentifier()
                .map_err(|e| e.to_string())?;
            let matches = key.to_string().unwrap_or_default() == id;
            windows::Win32::System::Com::CoTaskMemFree(Some(key.0.cast()));
            if !matches {
                continue;
            }
            let volume = session
                .cast::<ISimpleAudioVolume>()
                .map_err(|e| e.to_string())?;
            volume
                .SetMasterVolume(percent.min(100) as f32 / 100.0, std::ptr::null())
                .map_err(|e| e.to_string())?;
            return volume
                .SetMute(muted, std::ptr::null())
                .map_err(|e| e.to_string());
        }
    }
    Err("audio session ended; refresh the mixer".into())
}

// ─────────────────────────── Hot edge (cursor) ───────────────────────────

/// True when the cursor is pressed against the given screen edge, within the
/// middle 70% of that edge (the corners stay free — they're hot spots for
/// window buttons and the Start corner). Used to reveal a hidden dock. Only the
/// edge of the monitor `window` is on counts (0 = any).
pub fn cursor_at_edge(edge: &str, window: isize) -> bool {
    unsafe {
        let mut p = POINT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p).is_err() {
            return false;
        }
        let hmon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        if window != 0
            && MonitorFromWindow(HWND(window as *mut c_void), MONITOR_DEFAULTTONEAREST) != hmon
        {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        let r = mi.rcMonitor;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let in_x = p.x >= r.left + w * 15 / 100 && p.x <= r.right - w * 15 / 100;
        let in_y = p.y >= r.top + h * 15 / 100 && p.y <= r.bottom - h * 15 / 100;
        match edge {
            "top" => p.y <= r.top + 1 && in_x,
            "left" => p.x <= r.left + 1 && in_y,
            "right" => p.x >= r.right - 2 && in_y,
            _ => p.y >= r.bottom - 2 && in_x,
        }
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

#[cfg(test)]
mod apartment_tests {
    use super::*;
    use windows::Win32::System::Com::{CoUninitialize, COINIT_MULTITHREADED};

    #[test]
    fn scoped_audio_and_media_queries_release_owned_references_and_keep_borrowed_apartments() {
        std::thread::spawn(|| unsafe {
            {
                let _audio = AudioRuntime::new();
            }
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
            CoUninitialize();
            {
                let _media = MediaRuntime::new();
            }
            assert!(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
            CoUninitialize();
            assert!(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
            for _ in 0..10 {
                let _audio = AudioRuntime::new();
                let _media = MediaRuntime::new();
            }
            // The caller's STA must still exist after both borrowed scopes end.
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_err());
            CoUninitialize();
            // No leaked initialization references prevent switching afterward.
            assert!(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
            CoUninitialize();
        })
        .join()
        .unwrap();
    }
}
