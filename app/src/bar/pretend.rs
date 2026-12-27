//! For the tests on Windows, and never in a published Booki: what a line of a
//! file asks to be said, or to be shown on the notch.
use super::notes::{Button, Note, Tone};
use super::pill::Glance;
use super::sheet::{Act, Kind};
use std::sync::Mutex;
use std::time::Duration;

static SHOWN: Mutex<Option<Glance>> = Mutex::new(None);

pub(crate) fn glance() -> Option<Glance> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `note|glyph|text|detail|button|tone` or `volume|40`.
fn one(line: &str) -> Option<Note> {
    let parts: Vec<&str> = line.trim().split('|').collect();
    let part = |at: usize| parts.get(at).copied().unwrap_or("");
    let level = part(1).parse().unwrap_or(0.0);
    let shows = match part(0) {
        "volume" => Glance::Volume {
            level,
            muted: false,
        },
        "muted" => Glance::Volume { level, muted: true },
        "charging" => Glance::Charging(level),
        "battery" => Glance::Battery(level),
        "camera" | "mic" => Glance::Capture {
            names: part(1).into(),
            camera: part(0) == "camera",
        },
        "timer" => Glance::Timer {
            left: level as i64,
            part: level / 1500.0,
        },
        "download" => Glance::Download {
            percent: Some(level),
            failed: false,
        },
        "failed" => Glance::Download {
            percent: None,
            failed: true,
        },
        "song" => Glance::Song {
            art: String::new(),
            title: part(1).into(),
            film: false,
        },
        "done" => Glance::Done,
        "tray" => Glance::Tray(level as usize),
        "code" => return crate::app_notices::rehearse(part(1), part(2)),
        kind => {
            *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let glyphs = ["bell", "headphones", "timer", "download", "check"];
            let glyph = glyphs.into_iter().find(|glyph| *glyph == part(1));
            let tone = match part(5) {
                "yours" => Tone::Yours,
                "danger" => Tone::Danger,
                "done" => Tone::Done,
                _ => Tone::News,
            };
            let button = Button::new("", part(4), Act::Close).kind(Kind::Plain);
            let buttons = if part(4).is_empty() {
                Vec::new()
            } else {
                vec![button]
            };
            let note = Note::news(glyph.unwrap_or("bell"), part(2), buttons).says(part(3));
            return (kind == "note").then(|| note.toned(tone));
        }
    };
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(shows);
    None
}

pub(crate) fn listen() {
    let Ok(file) = std::env::var("BOOKI_SAYS") else {
        return;
    };
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let now = std::fs::read_to_string(&file).unwrap_or_default();
            if now == last {
                continue;
            }
            for note in now.lines().filter_map(one) {
                crate::bar::say(note);
            }
            #[cfg(windows)]
            super::screen::tell(super::screen::Tell::Known(super::desk::Known::Moved(
                None, None,
            )));
            last = now;
        }
    });
}
