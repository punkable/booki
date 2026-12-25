//! Booki herself, alive: the capybara of the Assistant, who listens, thinks,
//! speaks and is pleased. She is drawn anew for each moment from a few plain
//! shapes, the ones of data/marks.js, so she is sharp at any size and there is
//! no picture to load.
use std::fmt::Write;
use std::time::Instant;

const TAN: &str = "#dfaa75";
const BROWN: &str = "#b9875f";
const DEEP: &str = "#a87650";
const INK: &str = "#302f35";
const PALE: &str = "#f3dfc4";

/// What she is doing.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum State {
    /// She is there, and blinks now and then.
    #[default]
    Calm,
    /// Somebody is writing to her.
    Listens,
    Thinks,
    Talks,
    /// She has said it, and prepares the changes.
    Writes,
    /// Something was done as it was wanted.
    Pleased,
    Unsure,
    Asleep,
}

thread_local! {
    /// When she began to be, what she does, and since when.
    static ALIVE: std::cell::Cell<Option<(Instant, State, Instant)>> =
        const { std::cell::Cell::new(None) };
    /// The person wants nothing to move.
    pub(super) static STILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The seconds she has been there, and those she has been doing this.
pub(super) fn moment(state: State) -> (f32, f32) {
    if STILL.get() {
        return (1.0, 60.0);
    }
    let now = Instant::now();
    let (born, does, since) = ALIVE.get().unwrap_or((now, state, now));
    let since = if does == state { since } else { now };
    ALIVE.set(Some((born, state, since)));
    // It never grows so much that the steps are seen.
    let lived = now.duration_since(born).as_millis() % 3_600_000;
    let doing = now.duration_since(since).as_secs_f32();
    (lived as f32 / 1000.0, doing.min(3_600.0))
}

/// From 0 to 1 and there, softly.
fn ease(part: f32) -> f32 {
    let left = 1.0 - part.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// How open the eyes are: they shut for an instant every few seconds, and
/// now and then twice.
fn open(t: f32) -> f32 {
    let round = t % 7.3;
    let shut = |at: f32| ((round - at).abs() / 0.09).min(1.0);
    shut(2.1).min(shut(5.6)).min(shut(5.9))
}

/// Seconds until she looks different by herself. While she does something she
/// moves all the time; at rest there is only the blink to wait for.
pub(crate) fn next(state: State, t: f32, since: f32) -> f32 {
    const FRAME: f32 = 0.034;
    if since < 0.5 {
        return FRAME;
    }
    match state {
        State::Calm => {
            let round = t % 7.3;
            let ends = [2.0, 5.5].into_iter().find(|at| round < *at);
            let near = (2.0..2.2).contains(&round) || (5.5..6.0).contains(&round);
            if near {
                FRAME
            } else {
                (ends.unwrap_or(7.3 + 2.0) - round).clamp(FRAME, 3.0)
            }
        }
        State::Pleased if since > 1.6 => 3.0,
        State::Unsure => 0.12,
        State::Asleep => 0.09,
        _ => FRAME,
    }
}

/// Her, at that moment: `t` runs always, `since` from when she began it.
pub(crate) fn drawing(state: State, t: f32, since: f32) -> String {
    let k = ease(since / 0.32);
    let wave = |speed: f32| (t * speed).sin();
    let mut tilt = 0.0;
    let mut rise = wave(1.7) * 1.6;
    let (mut left, mut right) = ([0.0_f32; 2], [0.0_f32; 2]);
    match state {
        State::Calm => {}
        State::Listens => {
            tilt = 8.0 * k + wave(2.2) * 1.0;
            left[1] = -9.0 * k;
        }
        State::Thinks => {
            tilt = -4.0 * k + wave(1.1) * 2.5;
        }
        State::Talks => {
            tilt = wave(2.6) * 1.8;
            rise = wave(5.2) * 2.2;
        }
        State::Writes => {
            tilt = 3.0 * k + wave(3.4) * 0.8;
            rise = 5.0 * k;
        }
        State::Pleased => {
            let fades = (1.0 - since / 1.5).max(0.0);
            rise = -(since * 9.0).sin().abs() * 13.0 * fades;
            (left[0], right[0]) = (-2.0, 2.0);
        }
        State::Unsure => tilt = -9.0 * k,
        State::Asleep => {
            rise = 7.0 * k + wave(1.2) * 3.0;
            tilt = 3.0 * k;
        }
    }
    let mut svg = String::with_capacity(2600);
    let _ = write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320"><path fill="{TAN}" d="M30 322C34 276 84 {:.1} 160 {:.1}S286 276 290 322Z"/>"#,
        246.0 + rise * 0.3,
        242.0 + rise * 0.3,
    );
    // The head, which turns on the neck.
    let _ = write!(
        svg,
        r#"<g transform="translate(0 {rise:.2}) rotate({tilt:.2} 160 236) translate(38 26) scale(.7625)">"#
    );
    for (x, turn, [dx, dy]) in [(66.0, -16, left), (254.0, 16, right)] {
        let _ = write!(
            svg,
            r#"<ellipse fill="{TAN}" cx="{:.1}" cy="{:.1}" rx="31" ry="33" transform="rotate({turn} {x} 66)"/>"#,
            x + dx,
            66.0 + dy,
        );
    }
    let _ = write!(
        svg,
        r#"<path fill="{TAN}" d="M16 178C16 92 74 44 160 44S304 92 304 178V234A52 52 0 0 1 252 286H68A52 52 0 0 1 16 234Z"/><path fill="{BROWN}" d="M78 222A70 70 0 0 1 148 152H172A70 70 0 0 1 242 222V256A30 30 0 0 1 212 286H108A30 30 0 0 1 78 256Z"/>"#
    );
    face(&mut svg, state, (t, since, k));
    svg.push_str("</g>");
    hands(&mut svg, state, (t, k), rise);
    svg.push_str("</svg>");
    svg
}

fn line(svg: &mut String, wide: u8, path: &str) {
    let _ = write!(
        svg,
        r#"<path fill="none" stroke="{INK}" stroke-width="{wide}" stroke-linecap="round" stroke-linejoin="round" d="{path}"/>"#
    );
}

fn face(svg: &mut String, state: State, (t, since, k): (f32, f32, f32)) {
    const EYES: [f32; 2] = [54.0, 266.0];
    match state {
        State::Pleased => line(
            svg,
            12,
            "M36 154A18 18 0 0 1 72 154M248 154A18 18 0 0 1 284 154",
        ),
        State::Asleep | State::Writes => {
            line(
                svg,
                11,
                "M37 148A17 15 0 0 0 71 148M249 148A17 15 0 0 0 283 148",
            );
        }
        _ => {
            let shut = open(t);
            // She looks up and about while she thinks, and at you otherwise.
            let (dx, dy) = if state == State::Thinks {
                ((t * 0.9).sin() * 6.0, -6.0 * k)
            } else {
                (0.0, 0.0)
            };
            for x in EYES {
                if state == State::Thinks {
                    let _ = write!(
                        svg,
                        r#"<ellipse fill="{PALE}" cx="{x}" cy="150" rx="20" ry="{:.1}"/>"#,
                        (20.0 * shut).max(1.0)
                    );
                }
                let _ = write!(
                    svg,
                    r#"<ellipse fill="{INK}" cx="{:.1}" cy="{:.1}" rx="13" ry="{:.1}"/>"#,
                    x + dx,
                    150.0 + dy * shut,
                    (13.0 * shut).max(2.5)
                );
            }
        }
    }
    if state == State::Unsure {
        let _ = write!(svg, r#"<g transform="translate(0 {:.1})">"#, -8.0 * k);
        line(svg, 10, "M34 118Q54 104 76 112");
        svg.push_str("</g>");
    }
    if state != State::Talks {
        return line(svg, 12, "M134 192L160 212L186 192M160 212V258");
    }
    // The mouth goes with no beat of its own: two that never meet.
    let mouth = ((t * 13.0).sin() * 0.55 + (t * 7.7).sin() * 0.45).abs() * ease(since / 0.2);
    line(svg, 12, "M134 186L160 206L186 186M160 206V222");
    let deep = 5.0 + 23.0 * mouth;
    let _ = write!(
        svg,
        r##"<path fill="{INK}" d="M130 226H190C190 {a:.1} 178 {b:.1} 160 {b:.1}S130 {a:.1} 130 226Z"/><ellipse fill="#e5836d" cx="160" cy="{:.1}" rx="{:.1}" ry="{:.1}"/>"##,
        224.0 + deep * 0.86,
        16.0 * mouth.max(0.15),
        deep * 0.24,
        a = 226.0 + deep * 0.6,
        b = 226.0 + deep,
    );
}

/// What she holds, before her or on her head.
fn hands(svg: &mut String, state: State, (t, k): (f32, f32), rise: f32) {
    match state {
        State::Thinks => {
            // A paw at the chin, that taps.
            let up = (1.0 - k) * 60.0 + (t * 4.2).sin().max(0.0) * 4.0;
            let _ = write!(
                svg,
                r#"<g transform="translate(0 {up:.1})"><path fill="{DEEP}" d="M206 332C206 296 194 282 178 268A21 21 0 0 1 206 238C232 254 246 286 246 332Z"/></g>"#
            );
        }
        State::Writes => {
            let (dx, dy) = ((t * 9.0).sin() * 5.0, (t * 17.0).sin() * 2.0);
            let up = (1.0 - k) * 60.0;
            let _ = write!(
                svg,
                r##"<ellipse fill="{DEEP}" cx="222" cy="{:.1}" rx="34" ry="24"/><g transform="translate({dx:.1} {:.1})"><g transform="rotate(-28 104 270)"><rect fill="#f2b035" x="96" y="212" width="17" height="70"/><rect fill="#dd6f45" x="96" y="200" width="17" height="15" rx="4"/><path fill="{PALE}" d="M96 282H113L104.5 304Z"/><path fill="{INK}" d="M101 295H108L104.5 304Z"/></g><ellipse fill="{DEEP}" cx="98" cy="292" rx="33" ry="25"/></g>"##,
                298.0 + up,
                dy + up,
            );
        }
        State::Pleased => {
            // An orange lands on her head, as in a hot spring.
            let down = ease(k) * 1.0;
            let y = 38.0 + rise - (1.0 - down) * 80.0;
            let _ = write!(
                svg,
                r##"<circle fill="#f0932f" cx="160" cy="{y:.1}" r="26"/><path fill="#7a4a2e" d="M157 {a:.1}h6v9h-6Z"/><path fill="#4f8a55" d="M163 {b:.1}q5-15 24-13q-4 17-24 13"/>"##,
                a = y - 32.0,
                b = y - 26.0,
            );
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [State; 8] = [
        State::Calm,
        State::Listens,
        State::Thinks,
        State::Talks,
        State::Writes,
        State::Pleased,
        State::Unsure,
        State::Asleep,
    ];

    /// `BOOKI_CAPY=folder cargo test --lib capy` leaves her there, to be seen.
    #[test]
    fn she_is_whole_at_every_moment() {
        let folder = std::env::var("BOOKI_CAPY").ok();
        for (nth, state) in ALL.into_iter().enumerate() {
            for (at, since) in [0.0, 0.1, 0.2, 0.7, 1.3, 40.0].into_iter().enumerate() {
                let svg = drawing(state, 0.37 + since, since);
                assert!(!svg.contains("NaN") && !svg.contains("inf"), "{state:?}");
                let count = |what: &str| svg.matches(what).count();
                assert_eq!(count("<g"), count("</g>"), "{state:?}");
                if let Some(folder) = &folder {
                    std::fs::write(format!("{folder}/{nth}-{at}.svg"), &svg).unwrap();
                }
            }
        }
    }

    /// `BOOKI_CAPY_FILM=folder`: three seconds of each, for the README
    /// (tools/presentation/faces.mjs).
    #[test]
    fn she_can_be_filmed() {
        let Ok(folder) = std::env::var("BOOKI_CAPY_FILM") else {
            return;
        };
        for (nth, state) in ALL.into_iter().enumerate() {
            for frame in 0..72 {
                let at = frame as f32 / 24.0;
                // What takes a moment to begin has begun, but for the orange.
                let since = if state == State::Pleased {
                    at
                } else {
                    at + 1.0
                };
                let svg = drawing(state, 1.2 + at, since);
                std::fs::write(format!("{folder}/{nth}-{frame}.svg"), svg).unwrap();
            }
        }
    }

    #[test]
    fn at_rest_she_asks_for_little() {
        let mut t = 1.0;
        let mut frames = 0;
        while t < 61.0 {
            let wait = next(State::Calm, t, t);
            assert!(wait > 0.0);
            t += wait;
            frames += 1;
        }
        assert!(frames < 260, "{frames} in a minute");
        assert!(next(State::Thinks, 9.0, 9.0) < 0.05);
        assert!(next(State::Pleased, 9.0, 9.0) > 1.0, "the bounce is over");
    }
}
