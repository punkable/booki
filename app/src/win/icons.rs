//! Icons and thumbnails, as PNG.
use super::*;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// The large icon of a program, shortcut or Store app, as PNG.
pub(crate) fn app_icon_png(path: &str) -> Option<Vec<u8>> {
    let shell_path = path.replace('/', "\\");
    if shell_path
        .to_ascii_lowercase()
        .starts_with("shell:appsfolder\\")
    {
        unsafe { shell_image_png(&shell_path, 64, windows::Win32::UI::Shell::SIIGBF_ICONONLY) }
    } else {
        unsafe { extract_icon_png(&shell_path) }
    }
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
        if let Some(png) = shortcut_target(path).and_then(|target| icon_png_from(&target)) {
            return Some(png);
        }
    }
    // The shell's large drawing; the classic 32-pixel icon is blurry on the bar
    // and some programs do not have one.
    shell_image_png(path, 64, windows::Win32::UI::Shell::SIIGBF_ICONONLY)
        .or_else(|| icon_png_from(path))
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
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        if px[3] != 0 {
            has_alpha = true;
        }
    }
    // Some legacy icons carry no alpha channel — treat them as fully opaque.
    if !has_alpha {
        for px in buf.as_chunks_mut::<4>().0 {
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
/// thumbnail cache, so they're near-instant. As Windows has it, which is as it
/// is drawn: its size, and its colours with blue first and what is seen of each
/// already in them.
pub(crate) fn file_thumbnail(path: &str, size: i32) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::UI::Shell::{SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_RESIZETOFIT};
    let how = SIIGBF(SIIGBF_RESIZETOFIT.0 | SIIGBF_BIGGERSIZEOK.0);
    unsafe { shell_image(path, size, how, |picture| bgra_of(picture)) }
}

pub(crate) unsafe fn shell_image_png(
    path: &str,
    size: i32,
    flags: windows::Win32::UI::Shell::SIIGBF,
) -> Option<Vec<u8>> {
    shell_image(path, size, flags, |picture| hbitmap_png(picture))
}

unsafe fn shell_image<T>(
    path: &str,
    size: i32,
    flags: windows::Win32::UI::Shell::SIIGBF,
    reads: impl FnOnce(HBITMAP) -> Option<T>,
) -> Option<T> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName};
    let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
    let result = (|| {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
        let picture = item.GetImage(SIZE { cx: size, cy: size }, flags).ok()?;
        let read = reads(picture);
        let _ = DeleteObject(HGDIOBJ(picture.0));
        read
    })();
    if initialized {
        windows::Win32::System::Com::CoUninitialize();
    }
    result
}

/// The rows of a picture from the top, blue first. One whose fourth channel is
/// all empty, as those of a photo often are, is whole.
unsafe fn bgra_of(hbmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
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
    let pixels = buf.as_chunks_mut::<4>().0;
    if pixels.iter().all(|one| one[3] == 0) {
        pixels.iter_mut().for_each(|one| one[3] = 255);
    }
    Some((width as u32, height as u32, buf))
}

pub(crate) unsafe fn hbitmap_png(hbmp: HBITMAP) -> Option<Vec<u8>> {
    let (width, height, mut buf) = bgra_of(hbmp)?;
    // PNG wants red first, and its colours apart from how much is seen of them:
    // together, what is half seen at an edge comes out dark.
    for [blue, green, red, seen] in buf.as_chunks_mut::<4>().0 {
        std::mem::swap(blue, red);
        let all = u32::from(*seen);
        if all > 0 && all < 255 {
            for part in [blue, green, red] {
                *part = ((u32::from(*part) * 255 + all / 2) / all).min(255) as u8;
            }
        }
    }
    encode_png(width, height, &buf)
}
