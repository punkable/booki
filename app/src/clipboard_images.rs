//! Pictures in the clipboard history. The list keeps only a name and a size
//! for each; the pictures live here, as PNG, and on disk only when the person
//! has the history kept between restarts, protected like the texts.
use crate::{clipboard_storage, config, snapshot, win};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A larger picture is left to the app it came from.
const MAX_PIXELS: u64 = 40_000_000;
const MAX_BYTES: usize = 16 * 1024 * 1024;
/// All of them together; the oldest leave first.
pub(crate) const MAX_TOTAL: usize = 96 * 1024 * 1024;
const THUMB: u32 = 480;

static STORE: Mutex<Option<HashMap<String, Arc<Vec<u8>>>>> = Mutex::new(None);

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct ClipImage {
    pub(crate) id: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes: usize,
}

/// What an app put on the clipboard.
pub(crate) enum Copied {
    Png(Vec<u8>),
    /// A bitmap without its file header (CF_DIB).
    #[cfg_attr(not(windows), allow(dead_code))]
    Dib(Vec<u8>),
}

fn decode(copied: &Copied) -> Option<image::DynamicImage> {
    let fits = |w: u32, h: u32| u64::from(w) * u64::from(h) <= MAX_PIXELS;
    match copied {
        Copied::Png(bytes) => {
            let reader =
                image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
            let (w, h) = reader.into_dimensions().ok()?;
            if !fits(w, h) {
                return None;
            }
            image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()
        }
        Copied::Dib(bytes) => {
            use image::ImageDecoder;
            let decoder =
                image::codecs::bmp::BmpDecoder::new_without_file_header(Cursor::new(bytes)).ok()?;
            let (w, h) = decoder.dimensions();
            if !fits(w, h) {
                return None;
            }
            let image = image::DynamicImage::from_decoder(decoder).ok()?;
            // Many apps leave the fourth byte at zero, which would read as a
            // picture nobody can see.
            let empty = image.color().has_alpha()
                && image
                    .as_rgba8()
                    .is_some_and(|rgba| rgba.pixels().all(|p| p.0[3] == 0));
            Some(if empty {
                image::DynamicImage::ImageRgb8(image.to_rgb8())
            } else {
                image
            })
        }
    }
}

fn png_of(image: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn folder() -> PathBuf {
    config::config_dir().join("clipboard-images")
}

fn file(id: &str) -> PathBuf {
    folder().join(format!("{id}.dat"))
}

/// Ids are written into file names, so only our own shape is accepted.
fn is_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn with<T>(run: impl FnOnce(&mut HashMap<String, Arc<Vec<u8>>>) -> T) -> T {
    let mut store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    run(store.get_or_insert_with(HashMap::new))
}

/// Take a picture in. None when it cannot be read or is too large.
pub(crate) fn remember(copied: &Copied) -> Option<ClipImage> {
    let image = decode(copied)?;
    let png = match copied {
        Copied::Png(bytes) => bytes.clone(),
        Copied::Dib(_) => png_of(&image)?,
    };
    if png.len() > MAX_BYTES {
        return None;
    }
    let id: String = Sha256::digest(&png)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let entry = ClipImage {
        id: id.clone(),
        width: image.width(),
        height: image.height(),
        bytes: png.len(),
    };
    with(|store| store.insert(id, Arc::new(png)));
    Some(entry)
}

pub(crate) fn bytes(id: &str) -> Option<Arc<Vec<u8>>> {
    if !is_id(id) {
        return None;
    }
    if let Some(found) = with(|store| store.get(id).cloned()) {
        return Some(found);
    }
    let raw = std::fs::read(file(id)).ok()?;
    let plain = clipboard_storage::open(&raw, win::unprotect_data)?;
    let plain = Arc::new(plain);
    with(|store| store.insert(id.into(), plain.clone()));
    Some(plain)
}

/// Keep the pictures the list still names, in memory and, when asked, on disk.
pub(crate) fn settle(named: &HashSet<String>, kept: &HashSet<String>) {
    with(|store| store.retain(|id, _| named.contains(id)));
    if let Ok(entries) = std::fs::read_dir(folder()) {
        for entry in entries.flatten() {
            let path = entry.path();
            let id = path.file_stem().and_then(|name| name.to_str());
            if id.is_some_and(|id| is_id(id) && !kept.contains(id))
                && path.extension().is_some_and(|ext| ext == "dat")
                && snapshot::remove(&path).is_err()
            {
                crate::clipboard::CLIP_STORAGE_FAILED
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
    for id in kept {
        if file(id).exists() {
            continue;
        }
        let Some(png) = with(|store| store.get(id).cloned()) else {
            continue;
        };
        let _ = std::fs::create_dir_all(folder());
        let saved = clipboard_storage::payload(&png, win::protect_data(&png), cfg!(windows))
            .map_err(str::to_string)
            .and_then(|payload| snapshot::write_bytes(&file(id), &payload));
        if let Err(error) = saved {
            crate::clipboard::CLIP_STORAGE_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
            log::warn!("A clipboard picture could not be saved: {error}");
        }
    }
}

/// One large decode at a time. Hand pixels straight to the renderer.
pub(crate) fn thumbnail(id: &str) -> Option<image::RgbaImage> {
    static DECODER: Mutex<()> = Mutex::new(());
    let _guard = DECODER.lock().ok()?;
    let png = bytes(id)?;
    let reader =
        image::ImageReader::with_format(Cursor::new(png.as_slice()), image::ImageFormat::Png);
    let (w, h) = reader.into_dimensions().ok()?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok()?;
    Some(
        if w > THUMB || h > THUMB {
            image.thumbnail(THUMB, THUMB)
        } else {
            image
        }
        .into_rgba8(),
    )
}

/// A 32-bit bottom-up bitmap for apps that do not read PNG.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn dib_of(png: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let mut out = Vec::with_capacity(40 + image.len());
    out.extend(40u32.to_le_bytes()); // BITMAPINFOHEADER
    out.extend((width as i32).to_le_bytes());
    out.extend((height as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 4]); // BI_RGB
    out.extend((image.len() as u32).to_le_bytes());
    out.extend([0u8; 16]);
    for row in image.rows().rev() {
        for pixel in row {
            let [r, g, b, a] = pixel.0;
            // Transparent parts become white: most of these apps ignore alpha.
            let over =
                |c: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a))) / 255) as u8;
            out.extend([over(b), over(g), over(r), 255]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> image::DynamicImage {
        let mut image = image::RgbaImage::new(3, 2);
        image.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        image.put_pixel(2, 1, image::Rgba([0, 0, 255, 255]));
        image::DynamicImage::ImageRgba8(image)
    }

    #[test]
    fn a_bitmap_and_back_keeps_the_picture() {
        let dib = dib_of(&png_of(&picture()).unwrap()).unwrap();
        let read = decode(&Copied::Dib(dib)).unwrap().to_rgb8();
        assert_eq!(read.dimensions(), (3, 2));
        assert_eq!(read.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(read.get_pixel(2, 1).0, [0, 0, 255]);
        assert_eq!(
            read.get_pixel(1, 0).0,
            [255, 255, 255],
            "see-through is white"
        );
    }

    #[test]
    fn a_bitmap_whose_alpha_was_left_empty_is_still_visible() {
        let mut dib = dib_of(&png_of(&picture()).unwrap()).unwrap();
        for alpha in dib[40..].iter_mut().skip(3).step_by(4) {
            *alpha = 0;
        }
        let read = decode(&Copied::Dib(dib)).unwrap().to_rgba8();
        assert!(read.pixels().all(|p| p.0[3] == 255));
    }

    #[test]
    fn the_same_picture_has_the_same_name_and_nonsense_has_none() {
        let png = png_of(&picture()).unwrap();
        let a = remember(&Copied::Png(png.clone())).unwrap();
        let b = remember(&Copied::Png(png)).unwrap();
        assert_eq!(a, b);
        assert_eq!((a.width, a.height), (3, 2));
        assert_eq!(thumbnail(&a.id).unwrap().dimensions(), (3, 2));
        assert!(remember(&Copied::Png(b"not a picture".to_vec())).is_none());
        assert!(bytes("../../config").is_none(), "never a path");
    }
}
