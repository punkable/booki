//! The skies and the face of the clock: the only things of a widget that are
//! drawings in colour, made here so that they are Booki's own.
use crate::colour::{hex, Rgb};

const SUN: &str = "#ffc64a";
const RAIN: &str = "#5fb0f0";

/// A cloud and what goes with it, by the kind of sky (`sky.rs`).
pub(crate) fn sky(kind: &str, dark: bool) -> String {
    // Over a light card a white cloud or a pale moon would not be seen.
    let (cloud, shade, night) = if dark {
        ("#f2f6fc", "#c3cede", "#f3dfae")
    } else {
        ("#9fb3cc", "#7f96b3", "#dfb04c")
    };
    let over = |x: f32, y: f32, much: f32, fill: &str| {
        format!(
            "<g transform=\"translate({x} {y}) scale({much})\"><path fill=\"{fill}\" d=\"M9.5 30a8.500 8.500 0 0 1 .7-17A12 12 0 0 1 33 15.600 7.300 7.300 0 0 1 33 30z\"/></g>"
        )
    };
    let sun = |x: f32, y: f32, r: f32, rays: bool| {
        let rays = (0..8).filter(|_| rays).map(|nth| {
            let (sin, cos) = (nth as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let [a, b] = [r + 3.5, r + 7.0];
            format!(
                "<path d=\"M{:.1} {:.1}L{:.1} {:.1}\" stroke=\"{SUN}\" stroke-width=\"2.8\" stroke-linecap=\"round\"/>",
                x + a * sin,
                y - a * cos,
                x + b * sin,
                y - b * cos
            )
        });
        let rays: String = rays.collect();
        format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{SUN}\"/>{rays}")
    };
    let moon = |x: f32, y: f32, much: f32| {
        format!(
            "<g transform=\"translate({x} {y}) scale({much})\"><path fill=\"{night}\" d=\"M19 3A16 16 0 1 0 34 25 13.500 13.500 0 0 1 19 3z\"/></g>"
        )
    };
    let drops = |all: &[(f32, f32)], long: f32| -> String {
        let one = |(x, y): &(f32, f32)| {
            format!(
                "<path d=\"M{x} {y}L{:.1} {:.1}\" stroke=\"{RAIN}\" stroke-width=\"2.8\" stroke-linecap=\"round\"/>",
                x - long * 0.32,
                y + long
            )
        };
        all.iter().map(one).collect()
    };
    let whole = match kind {
        "sun" => sun(24.0, 24.0, 10.0, true),
        "moon" => moon(3.0, 3.0, 1.1),
        "cloud-sun" => sun(31.0, 16.0, 9.5, false) + &over(2.0, 10.0, 1.02, cloud),
        "cloud-moon" => moon(17.0, 1.0, 0.72) + &over(2.0, 10.0, 1.02, cloud),
        "cloud-fog" => {
            let line = |x: f32, y: f32, to: f32| {
                format!("<path d=\"M{x} {y}H{to}\" stroke=\"{shade}\" stroke-width=\"3\" stroke-linecap=\"round\"/>")
            };
            over(3.0, -3.0, 1.0, cloud) + &line(9.0, 35.0, 39.0) + &line(14.0, 42.0, 33.0)
        }
        "cloud-drizzle" => over(3.0, 0.0, 1.0, cloud) + &drops(&[(17.0, 36.0), (28.0, 36.0)], 5.0),
        "cloud-rain" => {
            over(3.0, -2.0, 1.0, cloud) + &drops(&[(15.0, 34.0), (24.0, 34.0), (33.0, 34.0)], 9.0)
        }
        "cloud-snow" => {
            let flake = |x: f32, y: f32| {
                format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"2.3\" fill=\"{RAIN}\"/>")
            };
            over(3.0, -2.0, 1.0, cloud)
                + &flake(14.0, 36.0)
                + &flake(24.0, 40.0)
                + &flake(34.0, 36.0)
        }
        "cloud-lightning" => {
            over(3.0, -2.0, 1.0, cloud)
                + &format!("<path fill=\"{SUN}\" d=\"M26 27l-9 11h6l-2 8 9-11h-6z\"/>")
        }
        _ => over(14.0, 2.0, 0.78, shade) + &over(2.0, 10.0, 1.02, cloud),
    };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\">{whole}</svg>")
}

/// A face with its hands, at a minute of the day.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn dial(minutes: u16, night: bool, accent: Rgb) -> String {
    let (face, ink, quiet) = if night {
        ("#1b1c21", "#f3eee6", "#77736b")
    } else {
        ("#f6f1e8", "#1d1b18", "#a39c90")
    };
    let accent = hex(accent);
    let turn = |part: f32, far: f32| {
        let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
        [24.0 + far * sin, 24.0 - far * cos]
    };
    let marks: String = (0..12)
        .map(|nth| {
            let [x, y] = turn(nth as f32 / 12.0, 19.0);
            let (r, fill) = match nth % 3 {
                0 => (1.6, accent.as_str()),
                _ => (0.9, quiet),
            };
            format!("<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r}\" fill=\"{fill}\"/>")
        })
        .collect();
    let hand = |part: f32, far: f32, wide: f32| {
        let [x, y] = turn(part, far);
        format!("<path d=\"M24 24L{x:.2} {y:.2}\" stroke=\"{ink}\" stroke-width=\"{wide}\" stroke-linecap=\"round\"/>")
    };
    let hour = hand(f32::from(minutes % 720) / 720.0, 10.5, 3.4);
    let minute = hand(f32::from(minutes % 60) / 60.0, 15.5, 2.4);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 48 48\"><circle cx=\"24\" cy=\"24\" r=\"23.5\" fill=\"{face}\"/>{marks}{hour}{minute}<circle cx=\"24\" cy=\"24\" r=\"2.7\" fill=\"{accent}\"/></svg>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hands_are_where_the_hour_says() {
        let three = dial(3 * 60, false, [1, 2, 3]);
        assert!(
            three.contains("L34.50 24.00") && three.contains("L24.00 8.50"),
            "{three}"
        );
        assert_eq!(dial(15 * 60, false, [1, 2, 3]), three);
        assert!(dial(0, true, [1, 2, 3]).contains("#1b1c21"));
    }

    #[test]
    fn each_sky_is_its_own() {
        let kinds = [
            "sun",
            "moon",
            "cloud",
            "cloud-sun",
            "cloud-moon",
            "cloud-fog",
            "cloud-drizzle",
            "cloud-rain",
            "cloud-snow",
            "cloud-lightning",
        ];
        let all: std::collections::HashSet<String> =
            kinds.iter().map(|kind| sky(kind, true)).collect();
        assert_eq!(all.len(), kinds.len());
        assert_ne!(sky("cloud", true), sky("cloud", false));
    }
}
