//! The page of Booki's own update: what version this is, what the next one
//! brings, how it comes and when it is put in place.
use super::super::sheet::{Act, Cell, Kind, Look, Renew};
use super::super::words::Words;
use super::build::{words, Build};
use super::Pref;
use crate::host::renew::Brings;
use std::collections::HashMap;

const GAP: f32 = 10.0;

/// The version there is to have.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Offer {
    pub version: String,
    /// Of what is brought, in bytes; 0 when it is not known.
    pub size: u64,
    /// What it brings, by language. A list of before 2.5 says nothing of it.
    pub news: HashMap<String, Brings>,
    /// Booki can put it by itself; if not, it is brought by hand.
    pub own: bool,
    /// It was asked not to be told again.
    pub skipped: bool,
    /// What went wrong the last time, by the word that tells it.
    pub trouble: Option<&'static str>,
}
impl Offer {
    pub(crate) fn brings(&self, lang: &str) -> Option<&Brings> {
        self.news.get(lang).or_else(|| self.news.get("en"))
    }
    /// "Faster · Safer · Clearer", for a note.
    pub(crate) fn gist(&self, lang: &str) -> String {
        let brings = self.brings(lang);
        let gains = brings.map_or(&[][..], |brings| &brings.gains[..]);
        let names: Vec<&str> = gains.iter().map(|[name, _]| name.as_str()).collect();
        match names.is_empty() {
            true => brings.map_or(String::new(), |brings| brings.headline.clone()),
            false => names.join(" · "),
        }
    }
}

/// What is being done to have it ready.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Step {
    /// How much of it is here, of how much (0: not known), and the seconds left.
    Brings {
        here: u64,
        whole: u64,
        left: Option<u32>,
    },
    Checks,
    Keeps,
}
impl Step {
    /// How far the download is.
    pub(crate) fn part(&self) -> Option<f32> {
        match self {
            Self::Brings { here, whole, .. } if *whole > 0 => {
                Some((*here as f32 / *whole as f32).min(1.0))
            }
            Self::Brings { .. } => None,
            _ => Some(1.0),
        }
    }
    fn nth(&self) -> usize {
        match self {
            Self::Brings { .. } => 0,
            Self::Checks => 1,
            Self::Keeps => 2,
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) enum Update {
    #[default]
    Unknown,
    /// This copy is not updated by itself.
    Dev,
    Looking,
    None,
    Failed,
    There(Offer),
    Coming(Offer, Step),
    /// It is here and checked. Whether it is put by itself when nobody uses
    /// the PC.
    Ready(Offer, bool),
}

/// "2.9 MB", with the point of the language.
pub(crate) fn megas(bytes: u64, words: &Words) -> String {
    let (_, point) = words.marks();
    let many = format!("{:.1}", bytes as f64 / 1_000_000.0);
    many.replace('.', &point.to_string())
}

pub(super) fn page(to: &mut Build) {
    to.title("refresh", to.t("updates.title"), to.t("updates.hint"));
    let own = to.state.facts.version.clone();
    let have = to.words.with("updates.have", "v", &own);
    match to.state.facts.update.clone() {
        Update::Dev => {
            to.pond("Booki Dev", to.t("ab.devUpdates"), 130.0);
        }
        Update::There(offer) => there(to, &offer, &have),
        Update::Coming(offer, step) => coming(to, &offer, &step),
        Update::Ready(offer, waits) => ready(to, &offer, waits),
        state => {
            let looked = to.state.facts.looked;
            let when = (looked > 0).then(|| {
                let ago = to.words.ago(to.eyes.now.ms, looked);
                to.words.with("updates.looked", "ago", &ago)
            });
            let (title, says, does) = match state {
                Update::Looking => ("updates.looking", have, None),
                Update::Failed => {
                    let says = to.t("updates.noLookSays").to_string();
                    ("updates.noLook", says, Some("focus.retry"))
                }
                Update::None => {
                    let says = [Some(have), when].into_iter().flatten();
                    let says = says.collect::<Vec<_>>().join(" · ");
                    ("updates.now", says, Some("updates.look"))
                }
                _ => ("updates.unknown", have, Some("updates.look")),
            };
            let at = to.pond(to.t(title), &says, 150.0);
            if let Some(does) = does {
                on_pond(to, at, does, Renew::Look);
            }
        }
    }
    to.open();
    if to.state.facts.update != Update::Dev {
        let (label, hint) = (to.t("updates.auto"), to.t("updates.autoHint"));
        to.toggle("lookForUpdates", true, label, hint);
    }
    let place = to.row(58.0);
    let past = Cell::new(place, Look::Leads, to.t("updates.past"));
    let past = past.says(to.t("updates.pastHint"));
    let news = Act::Pref(Pref::Do("whats-new", String::new()));
    to.push(past.does(news));
    to.end(to.t("premium.updateExplanation"));
}

fn on_pond(to: &mut Build, [x, y]: [f32; 2], says: &str, does: Renew) {
    let says = to.t(says);
    let wide = (to.measure)(says, 13.0, 600) + 34.0;
    let look = Look::Button {
        glyph: "",
        kind: Kind::Plain,
    };
    let cell = Cell::new([x, y, wide, 34.0], look, says);
    to.push(cell.does(Act::Renew(does)));
}

/// What can be done, side by side, or under one another where there is no room.
fn buttons(to: &mut Build, all: &[(&str, Kind, Act)]) {
    let (mut x, start) = (to.x, to.x);
    for (says, kind, act) in all {
        let says = to.t(says);
        let wide = ((to.measure)(says, 13.0, 600) + 34.0).min(to.wide);
        if x > start && x + wide > start + to.wide {
            x = start;
            to.y += 42.0;
        }
        let look = Look::Button {
            glyph: "",
            kind: *kind,
        };
        let cell = Cell::new([x, to.y, wide, 34.0], look, says);
        to.push(cell.does(act.clone()));
        x += wide + 8.0;
    }
    to.y += 52.0;
}

fn says(to: &mut Build, text: &str) {
    let tall = to.tall(text, 12.5, to.wide - 4.0);
    let place = [to.x + 2.0, to.y, to.wide - 4.0, tall + 2.0];
    to.push(Cell::new(place, words(12.5, false, true), text));
    to.y += tall + 14.0;
}

fn trouble(to: &mut Build, offer: &Offer) {
    if let Some(why) = offer.trouble {
        let why = to.t(why);
        to.notice(3, why, None);
    }
}

fn there(to: &mut Build, offer: &Offer, have: &str) {
    trouble(to, offer);
    let mut says = vec![to.t("updates.new").to_string()];
    if offer.size > 0 {
        says.push(format!("{} MB", megas(offer.size, to.words)));
    }
    says.push(have.into());
    to.pond(
        &format!("Booki {}", offer.version),
        &says.join(" · "),
        130.0,
    );
    if offer.skipped {
        self::says(to, to.t("updates.skipped"));
    }
    let brings = offer.brings(crate::native_text::current()).cloned();
    let brings = brings.unwrap_or_default();
    gains(to, &brings);
    let open = to.state.open.contains("updates.all");
    let all = match brings.sections.is_empty() {
        true => {
            let page = "https://github.com/punkable/booki/releases/latest";
            Act::Launch(page.into(), Vec::new())
        }
        false => Act::Pref(Pref::Fold("updates.all")),
    };
    let (get, hint) = match offer.own {
        true => ("updates.get", None),
        false => (
            "premium.manualUpdate",
            Some(to.t("premium.manualUpdateHint")),
        ),
    };
    let more = if open { "updates.less" } else { "updates.all" };
    let skip = if offer.skipped {
        "updates.unskip"
    } else {
        "updates.skip"
    };
    buttons(
        to,
        &[
            (get, Kind::Primary, Act::Renew(Renew::Get)),
            (more, Kind::Plain, all),
            (skip, Kind::Quiet, Act::Renew(Renew::Skip(!offer.skipped))),
        ],
    );
    if let Some(hint) = hint {
        self::says(to, hint);
    }
    if open && !brings.sections.is_empty() {
        let sections: Vec<_> = brings
            .sections
            .iter()
            .map(|(title, notes)| ("check", title.as_str(), notes.as_slice()))
            .collect();
        super::home::told_in_parts(to, &sections);
    }
}

/// The few things that are gained, each on its plate.
fn gains(to: &mut Build, brings: &Brings) {
    if brings.gains.is_empty() {
        if !brings.headline.is_empty() {
            says(to, &brings.headline);
        }
        return;
    }
    let many = brings.gains.len();
    let columns = if to.wide >= 520.0 { many } else { 1 };
    let wide = (to.wide - GAP * (columns as f32 - 1.0)) / columns as f32;
    let room = wide - 28.0;
    let bold = |text: &str| (to.measure)(text, 14.0, 600);
    let tall = |[name, says]: &[String; 2]| {
        let name = super::build::lines(name, room, &bold) as f32 * 19.0;
        (name, to.tall(says, 12.5, room))
    };
    let talls: Vec<(f32, f32)> = brings.gains.iter().map(tall).collect();
    let high = |(name, says): &(f32, f32)| name + says + 30.0;
    let most = talls.iter().map(high).fold(0.0, f32::max);
    let (mut x, mut y) = (to.x, to.y);
    for ([name, says], (first, second)) in brings.gains.iter().zip(&talls) {
        let tall = if columns > 1 {
            most
        } else {
            high(&(*first, *second))
        };
        to.push(Cell::new([x, y, wide, tall], Look::Plate, ""));
        let place = [x + 14.0, y + 12.0, room, *first];
        to.push(Cell::new(place, words(14.0, true, false), &**name));
        let place = [x + 14.0, y + 15.0 + first, room, second + 2.0];
        to.push(Cell::new(place, words(12.5, false, true), &**says));
        if columns > 1 {
            x += wide + GAP;
        } else {
            y += tall + 8.0;
        }
    }
    to.y = if columns > 1 { y + most } else { y - 8.0 } + 14.0;
}

const STEPS: [&str; 4] = [
    "updates.step1",
    "updates.step2",
    "updates.step3",
    "updates.step4",
];
/// What was done and what is still to come. `now` is the one at work.
fn steps(to: &mut Build, now: usize) {
    let names = STEPS.map(|key| to.t(key));
    let long = names.map(|name| (to.measure)(name, 13.0, 600) + 44.0);
    let one = long.iter().sum::<f32>() <= to.wide;
    let columns = if one { 4 } else { 2 };
    let wide = to.wide / columns as f32;
    for (nth, name) in names.into_iter().enumerate() {
        let place = [
            to.x + (nth % columns) as f32 * wide,
            to.y + (nth / columns) as f32 * 36.0,
            wide - 6.0,
            28.0,
        ];
        let look = Look::Step(nth as u8 + 1, now == nth);
        to.push(Cell::new(place, look, name).chosen(nth < now));
    }
    to.y += (4 / columns) as f32 * 36.0 + 10.0;
}

fn coming(to: &mut Build, offer: &Offer, step: &Step) {
    let title = match step {
        Step::Brings { .. } => match step.part() {
            Some(part) => format!("{:.0} %", part * 100.0),
            None => to.t("ab.downloading").into(),
        },
        _ => to.words.with("updates.comes", "v", &offer.version),
    };
    let mut says = vec![format!("Booki {}", offer.version)];
    if let Step::Brings { here, whole, left } = step {
        if *whole > 0 {
            let of = to
                .words
                .with("updates.of", "a", &megas(*here, to.words))
                .replace("{b}", &megas(*whole, to.words));
            says.push(of);
        }
        match left {
            Some(left @ 0..90) => {
                says.push(to.words.with("updates.left", "n", &left.to_string()));
            }
            Some(left) => {
                let left = left.div_ceil(60).to_string();
                says.push(to.words.with("updates.leftMin", "n", &left));
            }
            None => {}
        }
    }
    to.pond(&title, &says.join(" · "), 130.0);
    let bar = Look::Bar(step.part().unwrap_or(0.0), None);
    to.push(Cell::new([to.x, to.y, to.wide, 8.0], bar, ""));
    to.y += 24.0;
    steps(to, step.nth());
    if matches!(step, Step::Brings { .. }) {
        let stop = ("updates.stop", Kind::Plain, Act::Renew(Renew::Stop));
        buttons(to, &[stop]);
    }
    self::says(to, to.t("updates.goesOn"));
}

fn ready(to: &mut Build, offer: &Offer, waits: bool) {
    trouble(to, offer);
    let title = to.words.with("updates.ready", "v", &offer.version);
    to.pond(&title, to.t("updates.readySays"), 130.0);
    steps(to, 4);
    let calm = if waits {
        "updates.calmOff"
    } else {
        "updates.calm"
    };
    buttons(
        to,
        &[
            ("updates.put", Kind::Primary, Act::Renew(Renew::Put)),
            (calm, Kind::Plain, Act::Renew(Renew::Calm(!waits))),
        ],
    );
    if waits {
        self::says(to, to.t("updates.calmOn"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::words::words as told;
    use super::super::tests::drawn;
    use super::super::Prefs;
    use super::*;
    use crate::config::Config;

    pub(crate) fn offer() -> Offer {
        let one = Brings {
            headline: "Quick".into(),
            gains: ["Faster", "Safer", "Clearer"]
                .map(|name| [name.to_string(), "It says what it does, and when.".into()])
                .into(),
            sections: vec![("Movement".into(), vec!["A note of some length".into(); 3])],
        };
        Offer {
            version: "9.1.0".into(),
            size: 2_960_753,
            news: [("en".to_string(), one)].into(),
            own: true,
            ..Default::default()
        }
    }

    fn states() -> Vec<Update> {
        let brings = |here, whole, left| Step::Brings { here, whole, left };
        vec![
            Update::Unknown,
            Update::Dev,
            Update::Looking,
            Update::None,
            Update::Failed,
            Update::There(offer()),
            Update::There(Offer {
                skipped: true,
                trouble: Some("updates.noBring"),
                ..offer()
            }),
            // Of a list from before there were news in it.
            Update::There(Offer {
                own: false,
                news: HashMap::new(),
                size: 0,
                ..offer()
            }),
            Update::Coming(offer(), brings(0, 0, None)),
            Update::Coming(offer(), brings(1_800_000, 2_960_753, Some(4))),
            Update::Coming(offer(), brings(1, 2_960_753, Some(600))),
            Update::Coming(offer(), Step::Checks),
            Update::Coming(offer(), Step::Keeps),
            Update::Ready(offer(), false),
            Update::Ready(offer(), true),
        ]
    }

    #[test]
    fn nothing_leaves_its_place_however_it_is() {
        let now = serde_json::to_value(Config::default()).unwrap();
        for lang in ["en", "es", "pt", "fr", "de"] {
            for state in states() {
                for width in [super::super::LEAST[0], 960.0, 1600.0] {
                    let mut prefs = Prefs {
                        page: "updates",
                        ..Default::default()
                    };
                    prefs.open.insert("updates.all");
                    prefs.facts.update = state.clone();
                    prefs.facts.looked = 1;
                    let sheet = drawn(&prefs, &now, width, lang);
                    for cell in &sheet.cells {
                        let [x, y, w, h] = cell.at;
                        let inside = x >= 0.0 && x + w <= width + 0.5 && y >= 0.0 && h >= 0.0;
                        assert!(
                            inside,
                            "{lang} {width} {state:?}: {} {:?}",
                            cell.name, cell.at
                        );
                        assert!(!cell.name.contains('{'), "{lang}: {}", cell.name);
                    }
                }
            }
        }
    }

    #[test]
    fn each_moment_has_what_can_be_done_then() {
        let now = serde_json::to_value(Config::default()).unwrap();
        let does = |state: Update| -> Vec<Renew> {
            let mut prefs = Prefs {
                page: "updates",
                ..Default::default()
            };
            prefs.facts.update = state;
            let sheet = drawn(&prefs, &now, 960.0, "en");
            let acts = sheet.cells.into_iter().filter_map(|cell| match cell.act {
                Some(Act::Renew(what)) => Some(what),
                _ => None,
            });
            acts.collect()
        };
        assert_eq!(does(Update::None), [Renew::Look]);
        assert_eq!(does(Update::Looking), []);
        assert_eq!(
            does(Update::There(offer())),
            [Renew::Get, Renew::Skip(true)]
        );
        let coming = Step::Brings {
            here: 1,
            whole: 2,
            left: None,
        };
        assert_eq!(does(Update::Coming(offer(), coming)), [Renew::Stop]);
        assert_eq!(does(Update::Coming(offer(), Step::Checks)), []);
        assert_eq!(
            does(Update::Ready(offer(), true)),
            [Renew::Put, Renew::Calm(false)]
        );
    }

    #[test]
    fn it_is_told_in_the_language_there_is() {
        assert_eq!(offer().gist("es"), "Faster · Safer · Clearer");
        assert_eq!(Offer::default().gist("es"), "");
        assert_eq!(megas(2_960_753, told("es")), "3,0");
        assert_eq!(megas(2_960_753, told("en")), "3.0");
    }
}
