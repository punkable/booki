//! Icons and thumbnails, as PNG.
use super::*;
use base64::Engine;
use std::ffi::c_void;
use windows::core::Interface;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::CreateCompatibleDC;
use windows::Win32::Graphics::Gdi::DeleteDC;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Graphics::Gdi::GetDIBits;
use windows::Win32::Graphics::Gdi::GetObjectW;
use windows::Win32::Graphics::Gdi::BITMAP;
use windows::Win32::Graphics::Gdi::BITMAPINFO;
use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
use windows::Win32::Graphics::Gdi::BI_RGB;
use windows::Win32::Graphics::Gdi::DIB_RGB_COLORS;
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::Gdi::HGDIOBJ;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::CoCreateInstance;
use windows::Win32::System::Com::CoInitializeEx;
use windows::Win32::System::Com::IPersistFile;
use windows::Win32::System::Com::CLSCTX_INPROC_SERVER;
use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
use windows::Win32::System::Com::STGM_READ;
use windows::Win32::UI::Shell::IShellLinkW;
use windows::Win32::UI::Shell::SHGetFileInfoW;
use windows::Win32::UI::Shell::ShellLink;
use windows::Win32::UI::Shell::SHFILEINFOW;
use windows::Win32::UI::Shell::SHGFI_ICON;
use windows::Win32::UI::Shell::SHGFI_LARGEICON;
use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
use windows::Win32::UI::WindowsAndMessaging::GetIconInfo;
use windows::Win32::UI::WindowsAndMessaging::HICON;
use windows::Win32::UI::WindowsAndMessaging::ICONINFO;

/// Extract the large icon for a file/exe and return it as a base64 PNG data URI.
pub(crate) fn app_icon_data_uri(path: &str) -> Option<String> {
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
pub(crate) unsafe fn resolve_shortcut_target(path: &str) -> Option<String> {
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
pub(crate) unsafe fn icon_png_from(path: &str) -> Option<Vec<u8>> {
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

pub(crate) unsafe fn extract_icon_png(path: &str) -> Option<Vec<u8>> {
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

pub(crate) unsafe fn hicon_to_png(hicon: HICON) -> Option<Vec<u8>> {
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

pub(crate) fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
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
pub(crate) fn file_thumbnail(path: &str, size: i32) -> Option<String> {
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

pub(crate) unsafe fn shell_image_png(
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

pub(crate) unsafe fn hbitmap_png(hbmp: HBITMAP) -> Option<Vec<u8>> {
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
