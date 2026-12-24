//! Whole looks to start from. The first come from the desktop picture, and
//! change when it does; a theme is a colour and how much of it the bar takes.
use super::super::words::Words;
use crate::colour::{hex, parse, seen, shown, Lch, Rgb};
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Theme {
    pub id: String,
    /// It comes from the desktop picture.
    pub desk: bool,
    pub patch: Value,
}

const OWN: [(&str, &str); 9] = [
    ("sea", "#4f8ef7"),
    ("plum", "#b86bd6"),
    ("forest", "#4caf6e"),
    ("coral", "#f2705f"),
    ("honey", "#e3ab3a"),
    ("rose", "#e8639b"),
    ("mint", "#2bb6a3"),
    ("lavender", "#8b8cf0"),
    ("slate", "#8d96a3"),
];

/// A colour of one's own, and the bar in it.
pub(crate) fn own(accent: &str) -> Value {
    json!({ "colorSource": "custom", "accent": accent, "surfaceColor": "accent", "surfaceTint": "" })
}
fn from(source: &str, fill: &str) -> Value {
    json!({ "colorSource": source, "surfaceColor": fill, "surfaceTint": "" })
}

/// Eleven: the place of one's own makes twelve. The one that follows the
/// picture has its main colour, so the rest are the others.
pub(crate) fn all(accent: Option<&str>, colours: &[String]) -> Vec<Theme> {
    let theme = |id: &str, desk, patch| Theme {
        id: id.into(),
        desk,
        patch,
    };
    let mut all = Vec::new();
    if let Some(main) = accent.and_then(parse) {
        all.push(theme("wallpaper", true, from("wallpaper", "wallpaper")));
        let main = seen(main).hue;
        let far = |colour: &&String| {
            let apart = parse(colour).map_or(0.0, |one| seen(one).hue - main);
            ((apart + 540.0).rem_euclid(360.0) - 180.0).abs() > 24.0
        };
        let others = colours.iter().filter(far).take(3);
        all.extend(others.map(|one| theme(one, true, own(one))));
    }
    let mut booki = from("custom", "auto");
    booki["accent"] = "#dfaa75".into();
    all.push(theme("booki", false, booki));
    all.push(theme("windows", false, from("windows", "accent")));
    all.extend(OWN.map(|(id, colour)| theme(id, false, own(colour))));
    all.truncate(11);
    all
}

/// The one in use; none for a colour of one's own.
pub(crate) fn worn(now: &Value, all: &[Theme]) -> Option<usize> {
    let source = now["colorSource"].as_str().unwrap_or("custom");
    let accent = now["accent"].as_str().unwrap_or("").to_lowercase();
    all.iter().position(|theme| {
        theme.patch["colorSource"] == source
            && (source != "custom"
                || (theme.patch["accent"] == accent.as_str()
                    && theme.patch["surfaceColor"] == now["surfaceColor"]))
    })
}

/// A colour from its hue and how light it is (0–1), as vivid as it can be.
pub(crate) fn colour_at(hue: f32, light: f32) -> Rgb {
    shown(Lch {
        light: 0.42 + 0.48 * light,
        vivid: 0.2 * (1.0 - 0.5 * light),
        hue,
    })
}
pub(crate) fn light_of(colour: Rgb) -> f32 {
    ((seen(colour).light - 0.42) / 0.48).clamp(0.0, 1.0)
}
/// Any colour, from two numbers from 0 to 1.
pub(crate) fn surprise(hue: f32, light: f32) -> String {
    hex(colour_at(hue * 360.0, 0.45 + light * 0.3))
}

/// Which of ten families a colour is from, to call it by its name.
fn family(colour: Rgb) -> &'static str {
    let Lch { vivid, hue, .. } = seen(colour);
    if vivid < 0.03 {
        return "hue.grey";
    }
    let all = [
        (15.0, "hue.pink"),
        (42.0, "hue.red"),
        (80.0, "hue.orange"),
        (112.0, "hue.yellow"),
        (165.0, "hue.green"),
        (212.0, "hue.teal"),
        (268.0, "hue.blue"),
        (292.0, "hue.indigo"),
        (325.0, "hue.purple"),
    ];
    let found = all.into_iter().find(|(end, _)| hue < *end);
    found.map_or("hue.pink", |(_, name)| name)
}

pub(crate) fn name<'a>(theme: Option<&Theme>, words: &'a Words) -> &'a str {
    let Some(theme) = theme else {
        return words.get("themes.own");
    };
    match theme.id.as_str() {
        "booki" => "Booki",
        "windows" => "Windows",
        id => match parse(id) {
            Some(colour) => words.get(family(colour)),
            None => words.get(&format!("themes.{id}")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_gives_the_first_ones_and_there_are_always_eleven() {
        assert_eq!(all(None, &[])[0].id, "booki");
        let colours = ["#2060c0", "#2463c4", "#c06020", "#20c060"].map(String::from);
        let some = all(Some("#2060c0"), &colours);
        assert_eq!(some.len(), 11);
        assert_eq!(some[0].id, "wallpaper");
        // The two blues are its main colour.
        assert_eq!(
            (some[1].id.as_str(), some[2].id.as_str()),
            ("#c06020", "#20c060")
        );
        assert_eq!(some[3].id, "booki");
    }

    #[test]
    fn the_one_in_use_is_known_and_a_colour_of_your_own_is_none() {
        let some = all(None, &[]);
        for (at, theme) in some.iter().enumerate() {
            let mut now = json!({ "accent": "#123456" });
            for (key, value) in theme.patch.as_object().unwrap() {
                now[key] = value.clone();
            }
            assert_eq!(worn(&now, &some), Some(at), "{}", theme.id);
        }
        assert_eq!(worn(&own("#123456"), &some), None);
    }

    #[test]
    fn a_colour_is_found_again_by_its_hue_and_light() {
        for hue in [10.0, 100.0, 250.0] {
            for light in [0.2, 0.5, 0.8] {
                let made = colour_at(hue, light);
                assert!((light_of(made) - light).abs() < 0.03);
                assert!((seen(made).hue - hue).abs() < 6.0, "{hue} {light}");
            }
        }
    }
}
