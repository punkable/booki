//! Colours by eye. Oklab: equal steps look equal, so a colour can be made
//! lighter or calmer and stay the same colour. HSL does not do that: its
//! yellow glares and its blue is almost black.

pub(crate) type Rgb = [u8; 3];

/// How light (0–1), how vivid (0 is grey) and which hue, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lch {
    pub light: f32,
    pub vivid: f32,
    pub hue: f32,
}

fn linear(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn byte(linear: f32) -> u8 {
    let v = linear.clamp(0.0, 1.0);
    let v = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round() as u8
}

pub(crate) fn seen([r, g, b]: Rgb) -> Lch {
    let [r, g, b] = [linear(r), linear(g), linear(b)];
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    Lch {
        light: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        vivid: a.hypot(b),
        hue: b.atan2(a).to_degrees().rem_euclid(360.0),
    }
}

/// The colour on a screen, as vivid as it can show it at that light.
pub(crate) fn shown(colour: Lch) -> Rgb {
    let at = |vivid: f32| {
        let (sin, cos) = colour.hue.to_radians().sin_cos();
        let (a, b) = (vivid * cos, vivid * sin);
        let l = (colour.light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (colour.light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (colour.light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    };
    let mut vivid = colour.vivid;
    while vivid > 0.0 && at(vivid).iter().any(|v| !(-0.001..=1.001).contains(v)) {
        vivid -= 0.004;
    }
    at(vivid.max(0.0)).map(byte)
}

/// `#rrggbb`, or nothing when it is written another way.
pub(crate) fn parse(text: &str) -> Option<Rgb> {
    let digits = text.trim().strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// `a` moved towards `b` by `amount` (0–1).
/// A colour by its hue (0–1), how vivid and how light it is.
pub(crate) fn of_hue(hue: f32, vivid: f32, light: f32) -> Rgb {
    let reach = vivid * light.min(1.0 - light);
    [0.0, 8.0, 4.0].map(|step| {
        let k = (step + hue * 12.0).rem_euclid(12.0);
        let part = light - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (part.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}
/// Its hue (0–1), and whether it has any.
pub(crate) fn hue_of(colour: Rgb) -> Option<f32> {
    let [r, g, b] = colour.map(|part| f32::from(part) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let far = most - least;
    if far < 0.04 {
        return None;
    }
    let hue = if most == r {
        (g - b) / far
    } else if most == g {
        (b - r) / far + 2.0
    } else {
        (r - g) / far + 4.0
    };
    Some((hue / 6.0).rem_euclid(1.0))
}

pub(crate) fn mix(a: Rgb, b: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|i| {
        let (from, to) = (f32::from(a[i]), f32::from(b[i]));
        (from + (to - from) * amount).round().clamp(0.0, 255.0) as u8
    })
}

/// How much light it gives (0–1), as contrast is measured.
pub(crate) fn luminance([r, g, b]: Rgb) -> f32 {
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// 1 to 21: 4.5 is comfortable text, 3 a mark that can be seen.
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(crate) fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// The colours a picture is made of, the one that weighs most first: how much
/// of it there is and how vivid it is both count. They come out as light and as
/// vivid as an accent has to be to show on a dock.
pub(crate) fn palette(pixels: &[Rgb], most: usize) -> Vec<String> {
    const PARTS: usize = 36;
    const WIDE: f32 = 360.0 / PARTS as f32;
    // Each part of the wheel: its weight and the sum of its light and colour.
    let mut wheel = [[0f32; 4]; PARTS];
    for colour in pixels.iter().copied().map(seen) {
        // Greys, and what is nearly black or white, have no colour to give.
        if colour.vivid < 0.035 || !(0.18..0.97).contains(&colour.light) {
            continue;
        }
        let (sin, cos) = colour.hue.to_radians().sin_cos();
        let part = &mut wheel[(colour.hue / WIDE) as usize % PARTS];
        part[0] += colour.vivid;
        part[1] += colour.vivid * colour.vivid;
        part[2] += colour.vivid * cos;
        part[3] += colour.vivid * sin;
    }
    let whole: f32 = wheel.iter().map(|part| part[0]).sum();
    // Neighbours belong together: a sky is not three blues.
    let mut peaks: Vec<(f32, Lch)> = (0..PARTS)
        .map(|i| {
            let near = [i, (i + 1) % PARTS, (i + PARTS - 1) % PARTS];
            let sum = |k: usize| near.iter().map(|&n| wheel[n][k]).sum::<f32>();
            let colour = Lch {
                light: 0.72,
                vivid: (sum(1) / sum(0).max(f32::EPSILON)).clamp(0.11, 0.17),
                hue: sum(3).atan2(sum(2)).to_degrees().rem_euclid(360.0),
            };
            (sum(0), colour)
        })
        .filter(|(weight, _)| *weight > whole * 0.03 && *weight > pixels.len() as f32 * 0.0012)
        .collect();
    peaks.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<Lch> = Vec::new();
    for (_, colour) in peaks {
        if kept.len() < most && kept.iter().all(|k| apart(k.hue, colour.hue) > 32.0) {
            kept.push(colour);
        }
    }
    kept.into_iter().map(|c| hex(shown(c))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue(hex: &str) -> f32 {
        let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        seen([part(1), part(3), part(5)]).hue
    }

    #[test]
    fn a_colour_survives_the_way_there_and_back() {
        for colour in [
            [223, 170, 117],
            [0, 120, 212],
            [255, 255, 255],
            [0, 0, 0],
            [187, 38, 73],
        ] {
            assert_eq!(shown(seen(colour)), colour);
        }
        // More than a screen can show becomes the most it can.
        let wild = shown(Lch {
            light: 0.7,
            vivid: 0.4,
            hue: 145.0,
        });
        assert!((seen(wild).hue - 145.0).abs() < 4.0, "{wild:?}");
    }

    #[test]
    fn a_landscape_gives_its_sky_and_its_sunset_the_larger_first() {
        let mut pixels = vec![[70, 130, 200]; 600];
        pixels.extend(vec![[90, 150, 215]; 300]);
        pixels.extend(vec![[240, 150, 80]; 250]);
        pixels.extend(vec![[30, 30, 32]; 900]);
        let found = palette(&pixels, 4);
        assert_eq!(found.len(), 2, "one blue, one orange: {found:?}");
        assert!(apart(hue(&found[0]), seen([80, 140, 208]).hue) < 8.0);
        assert!(apart(hue(&found[1]), seen([240, 150, 80]).hue) < 8.0);
    }

    #[test]
    fn a_grey_picture_or_a_speck_of_colour_gives_none() {
        assert!(palette(&[[120, 120, 122]; 500], 4).is_empty());
        let mut pixels = vec![[20, 20, 22]; 4000];
        pixels[7] = [255, 0, 0];
        assert!(palette(&pixels, 4).is_empty());
    }

    #[test]
    fn what_comes_out_shows_on_a_dark_and_on_a_light_dock() {
        let dusk = [[60, 20, 90], [20, 60, 30], [90, 20, 20], [20, 40, 100]];
        for found in dusk.map(|colour| palette(&[colour; 300], 1)) {
            let light = {
                let part = |i: usize| u8::from_str_radix(&found[0][i..i + 2], 16).unwrap();
                seen([part(1), part(3), part(5)]).light
            };
            assert!((0.66..0.78).contains(&light), "{found:?} {light}");
        }
    }
}
