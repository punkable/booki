//! What the desktop picture says about colour: an accent taken from it, and how
//! dark and how light it is along each edge of the screen, where the dock's
//! glass sits. Read once per picture and shared by every window.
#![cfg_attr(not(windows), allow(dead_code))]
use crate::colour;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

/// The darkest and the lightest grey (0–255) behind a dock on that edge. The
/// very extremes are left out: a star or a lamp is not what text sits on.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct Tones {
    pub dark: u8,
    pub light: u8,
}
/// Not known: it can be anything.
impl Default for Tones {
    fn default() -> Self {
        Self {
            dark: 0,
            light: 255,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct Wallpaper {
    /// `#rrggbb`, or None for a picture without colour.
    pub accent: Option<String>,
    /// The colours it is made of, for themes that go with it.
    pub colours: Vec<String>,
    pub top: Tones,
    pub bottom: Tones,
    pub left: Tones,
    pub right: Tones,
}

/// What a desktop shows.
pub(crate) enum Desktop {
    /// The path of a picture.
    Picture(String),
    /// One colour all over.
    Plain([u8; 3]),
}

/// The size a picture is looked at: small enough to be instant, large enough
/// for an edge to have its own rows.
const LOOK: u32 = 96;
/// How deep into the picture a dock and its blur reach.
const EDGE: f32 = 0.16;

/// The grey as bright as a colour (Rec. 709 on the stored values, which is how
/// the glass mixes them too).
fn grey([r, g, b]: [u8; 3]) -> u8 {
    (f32::from(r) * 0.2126 + f32::from(g) * 0.7152 + f32::from(b) * 0.0722).round() as u8
}

fn tones(mut greys: Vec<u8>) -> Tones {
    if greys.is_empty() {
        return Tones {
            dark: 0,
            light: 255,
        };
    }
    greys.sort_unstable();
    let at = |share: f32| greys[((greys.len() - 1) as f32 * share).round() as usize];
    Tones {
        dark: at(0.05),
        light: at(0.95),
    }
}

/// The average of the most vivid (saturated and bright) tenth of the picture.
/// None when even those have no colour to speak of.
fn accent(pixels: &[[u8; 3]]) -> Option<String> {
    let vivid = |[r, g, b]: &[u8; 3]| {
        let high = f32::from(*r.max(g).max(b));
        let low = f32::from(*r.min(g).min(b));
        if high == 0.0 {
            0.0
        } else {
            (high - low) / high * (high / 255.0)
        }
    };
    let mut scored: Vec<_> = pixels.iter().map(|p| (vivid(p), *p)).collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.truncate((scored.len() / 10).max(1));
    if scored.first()?.0 < 0.08 {
        return None;
    }
    let count = scored.len() as u32;
    let mean = |i: usize| scored.iter().map(|(_, p)| u32::from(p[i])).sum::<u32>() / count;
    Some(format!("#{:02x}{:02x}{:02x}", mean(0), mean(1), mean(2)))
}

/// `pixels` row by row, `width` to a row.
fn describe(pixels: &[[u8; 3]], width: usize) -> Wallpaper {
    let height = pixels.len() / width.max(1);
    let deep = |size: usize| ((size as f32 * EDGE).ceil() as usize).max(1);
    let (rows, columns) = (deep(height), deep(width));
    let part = |keep: &dyn Fn(usize, usize) -> bool| {
        tones(
            pixels
                .iter()
                .enumerate()
                .filter(|(i, _)| keep(i % width, i / width))
                .map(|(_, p)| grey(*p))
                .collect(),
        )
    };
    Wallpaper {
        accent: accent(pixels),
        colours: colour::palette(pixels, 4),
        top: part(&|_, y| y < rows),
        bottom: part(&|_, y| y + rows >= height),
        left: part(&|x, _| x < columns),
        right: part(&|x, _| x + columns >= width),
    }
}

/// What a desktop looks like.
pub(crate) fn seen(desktop: &Desktop) -> Option<Wallpaper> {
    match desktop {
        Desktop::Picture(path) => read(path),
        Desktop::Plain(colour) => Some(plain(*colour)),
    }
}

fn plain(colour: [u8; 3]) -> Wallpaper {
    describe(&[colour], 1)
}

/// By what is in it: many a picture is called .png and is something else, and
/// Windows shows it all the same.
fn picture(path: &str) -> Option<image::DynamicImage> {
    let read = image::ImageReader::open(path).ok()?;
    read.with_guessed_format().ok()?.decode().ok()
}

type Read = (String, Option<SystemTime>, Wallpaper);
static LAST: Mutex<Option<Read>> = Mutex::new(None);

/// What a picture looks like. The same file with the same date is not opened
/// twice: Windows announces a "settings change" for many other things.
fn read(path: &str) -> Option<Wallpaper> {
    let modified = Path::new(path).metadata().and_then(|m| m.modified()).ok();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((known, date, seen)) = last.as_ref() {
        if known == path && *date == modified {
            return Some(seen.clone());
        }
    }
    let small = picture(path)?.thumbnail(LOOK, LOOK).to_rgb8();
    let pixels: Vec<[u8; 3]> = small.pixels().map(|p| p.0).collect();
    let seen = describe(&pixels, small.width() as usize);
    *last = Some((path.to_string(), modified, seen.clone()));
    Some(seen)
}

/// A small copy of the picture, for the preview in Settings: enough for its
/// width on a sharp display, and light enough to hand over at once.
pub(crate) fn copy(path: &str) -> Option<Vec<u8>> {
    const SIZE: (u32, u32) = (1360, 560);
    let whole = picture(path)?;
    let copy = whole.resize_to_fill(SIZE.0, SIZE.1, image::imageops::FilterType::Triangle);
    let mut jpeg = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82);
    copy.to_rgb8().write_with_encoder(encoder).ok()?;
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bright sky over a dark ground, as many desktops are.
    fn landscape() -> Vec<[u8; 3]> {
        (0..100usize)
            .map(|i| {
                if i / 10 < 5 {
                    [200, 220, 240]
                } else {
                    [20, 30, 10]
                }
            })
            .collect()
    }

    #[test]
    fn each_edge_has_its_own_tones() {
        let seen = describe(&landscape(), 10);
        assert!(seen.top.dark > 200, "{:?}", seen.top);
        assert!(seen.bottom.light < 40, "{:?}", seen.bottom);
        assert!(
            seen.left.dark < 40 && seen.left.light > 200,
            "{:?}",
            seen.left
        );
    }

    #[test]
    fn a_lamp_in_the_night_does_not_make_it_light() {
        let mut pixels = vec![[10, 10, 14]; 400];
        pixels[5] = [255, 255, 255];
        assert!(describe(&pixels, 20).top.light < 20);
    }

    #[test]
    fn the_copy_for_the_preview_is_small_and_never_stretched() {
        let file = std::env::temp_dir().join(format!("booki-desk-{}.png", std::process::id()));
        image::RgbImage::from_pixel(600, 600, image::Rgb([20, 90, 160]))
            .save(&file)
            .unwrap();
        let copied = copy(&file.to_string_lossy()).unwrap();
        let copied = image::load_from_memory(&copied).unwrap();
        assert_eq!((copied.width(), copied.height()), (1360, 560));
        let _ = std::fs::remove_file(&file);
        assert!(copy(&file.to_string_lossy()).is_none());
    }

    #[test]
    fn a_grey_picture_has_no_accent_and_a_vivid_one_does() {
        assert_eq!(describe(&[[90, 90, 92]; 50], 10).accent, None);
        assert_eq!(plain([0x33, 0xcc, 0x66]).accent.as_deref(), Some("#33cc66"));
    }
}
