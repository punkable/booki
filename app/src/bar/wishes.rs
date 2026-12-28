//! What is asked for in the launcher with a few words: something now ("volume
//! 40"), something later ("mute in 20 min"), a task ("gym at 8") or a setting,
//! that is changed right there. All of it is worked out here; what is not
//! understood may be asked to OpenCode, if the person connected it, and comes
//! back as one of these same wishes: nothing else can be done with an answer.
use super::sense::{self, Moment};
use super::words::{days_of, Now, Words};
use crate::util::plain;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Something that can wait for its hour.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Does {
    Mute,
    Unmute,
    Lock,
    Sleep,
    /// Do not disturb, and its end.
    Quiet,
    Loud,
    /// Pause, or play.
    Music,
    Open(String, String),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Wish {
    /// In milliseconds since 1970.
    At(Does, i64),
    Volume(u32),
    Timer(i64),
    Task(String, Option<Moment>),
    Set(&'static str, Value),
}

/// One that waits for its hour.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Later {
    pub id: u64,
    pub at: i64,
    pub does: Does,
    /// It was said that it comes.
    #[serde(default)]
    pub warned: bool,
}

/// How each is said, with none of the small words.
const SAID: [(Does, &[&str]); 7] = [
    (
        Does::Mute,
        &[
            "silenciar",
            "silencia",
            "silencio",
            "mute",
            "mutear",
            "mutea",
            "quitar sonido",
            "silence",
            "mudo",
            "couper son",
            "coupe son",
            "stumm",
            "stummschalten",
            "ton aus",
        ],
    ),
    (
        Does::Unmute,
        &[
            "quitar silencio",
            "activar sonido",
            "poner sonido",
            "unmute",
            "sound on",
            "ativar som",
            "remettre son",
            "ton an",
        ],
    ),
    (
        Does::Lock,
        &[
            "bloquear",
            "bloquea",
            "bloquear pantalla",
            "lock",
            "lock screen",
            "verrouiller",
            "verrouille",
            "sperren",
            "bloquear tela",
        ],
    ),
    (
        Does::Sleep,
        &[
            "suspender",
            "suspende",
            "dormir",
            "sleep",
            "suspend",
            "mettre en veille",
            "veille",
            "ruhezustand",
            "energie sparen",
        ],
    ),
    (
        Does::Quiet,
        &[
            "no molestar",
            "activar no molestar",
            "poner no molestar",
            "do not disturb",
            "dnd",
            "nao perturbe",
            "nao incomodar",
            "ne pas deranger",
            "nicht storen",
        ],
    ),
    (
        Does::Loud,
        &[
            "quitar no molestar",
            "desactivar no molestar",
            "do not disturb off",
            "dnd off",
            "desativar nao perturbe",
            "desactiver ne pas deranger",
            "nicht storen aus",
        ],
    ),
    (
        Does::Music,
        &[
            "pausar",
            "pausa",
            "pause",
            "pausar musica",
            "parar musica",
            "stop music",
            "pause music",
            "couper musique",
            "pausar som",
            "musik aus",
            "musik pause",
            "play",
            "reproducir",
            "poner musica",
            "play music",
            "tocar musica",
            "musik an",
        ],
    ),
];
const SMALL: [&str; 24] = [
    "el",
    "la",
    "los",
    "las",
    "lo",
    "mi",
    "the",
    "my",
    "o",
    "a",
    "os",
    "as",
    "le",
    "les",
    "mon",
    "ma",
    "den",
    "die",
    "das",
    "pc",
    "ordenador",
    "computer",
    "computador",
    "windows",
];
const OPEN: [&str; 9] = [
    "abrir", "abre", "open", "launch", "ouvrir", "ouvre", "offnen", "offne", "abra",
];
const LOUD: [&str; 5] = ["volumen", "volume", "lautstarke", "sonido", "som"];
const TIMER: [&str; 15] = [
    "temporizador",
    "timer",
    "pomodoro",
    "enfoque",
    "focus",
    "foco",
    "concentrarme",
    "minuteur",
    "concentration",
    "fokus",
    "cronometro",
    "eieruhr",
    "countdown",
    "cuenta",
    "stoppuhr",
];
const REMIND: [&str; 21] = [
    "recordar",
    "recuerdame",
    "recordarme",
    "recuerda",
    "remind",
    "remember",
    "lembrar",
    "lembre",
    "lembra",
    "rappelle",
    "rappeler",
    "erinnere",
    "erinnern",
    "tarea",
    "task",
    "todo",
    "tarefa",
    "tache",
    "aufgabe",
    "apuntar",
    "apunta",
];
/// What may go between "remind" and what it is about.
const JOINS: [&str; 22] = [
    "me", "to", "that", "que", "de", "moi", "mich", "an", "daran", "dass", "a", "mim", "about",
    "of", "sobre", "me-moi", "nueva", "new", "nova", "nouvelle", "neue", ":",
];

fn list(text: &str) -> Vec<String> {
    let bare = |word: &str| {
        let word = plain(word);
        word.trim_matches(|c: char| ",;.!?¿¡".contains(c))
            .to_string()
    };
    text.split_whitespace()
        .map(bare)
        .filter(|word| !word.is_empty())
        .collect()
}

fn does(text: &str, apps: &[(String, String)]) -> Option<Does> {
    let all = list(text);
    let few: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|word| !SMALL.contains(word))
        .collect();
    let said = few.join(" ");
    if let Some((does, _)) = SAID.iter().find(|(_, ways)| ways.contains(&said.as_str())) {
        return Some(does.clone());
    }
    let (first, name) = few.split_first()?;
    if !OPEN.contains(first) || name.is_empty() {
        return None;
    }
    app_named(&name.join(" "), apps).map(|(name, path)| Does::Open(name, path))
}

/// The app with that name, or the shortest one that begins with it.
pub(crate) fn app_named(name: &str, apps: &[(String, String)]) -> Option<(String, String)> {
    let name = plain(name);
    let same = |one: &&(String, String)| plain(&one.0) == name;
    let begins = |one: &&(String, String)| plain(&one.0).starts_with(&name);
    let near = || apps.iter().filter(begins).min_by_key(|one| one.0.len());
    apps.iter().find(same).or_else(near).cloned()
}

/// "10", "25 min", "25min": how many minutes, when that is all there is.
fn minutes(words: &[String], unit: bool) -> Option<i64> {
    let text = words.join(" ");
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    let rest = text[digits.len()..].trim();
    let name = [
        "min", "mins", "m", "minuto", "minutos", "minute", "minutes", "minuten", "min.",
    ];
    let known = name.contains(&rest) || (rest.is_empty() && !unit);
    let many: i64 = digits.parse().ok()?;
    (known && (1..=180).contains(&many)).then_some(many)
}

/// What these words ask for. `apps` are those that can be opened.
pub(crate) fn read(text: &str, now: &Now, apps: &[(String, String)]) -> Option<Wish> {
    let text = text.trim();
    if text.chars().count() > 200 {
        return None;
    }
    let all = list(text);
    let first = all.first()?.as_str();
    // The dark, and the light.
    let themed = [
        "modo", "tema", "mode", "theme", "design", "modus", "dunkles", "helles",
    ];
    if all.len() <= 3 && all.iter().any(|word| themed.contains(&word.as_str())) {
        let one = |names: &[&str]| all.iter().any(|word| names.contains(&word.as_str()));
        if one(&["oscuro", "dark", "escuro", "sombre", "dunkel", "dunkles"]) {
            return Some(Wish::Set("theme", "dark".into()));
        }
        if one(&["claro", "light", "clair", "hell", "helles"]) {
            return Some(Wish::Set("theme", "light".into()));
        }
    }
    let rest: Vec<String> = all[1..]
        .iter()
        .filter(|word| !SMALL.contains(&word.as_str()))
        .cloned()
        .collect();
    if LOUD.contains(&first) {
        let level = rest
            .iter()
            .find_map(|word| word.trim_end_matches('%').parse::<u32>().ok());
        if let Some(level) = level.filter(|level| *level <= 100 && rest.len() <= 3) {
            return Some(Wish::Volume(level));
        }
    }
    if let Some(many) = minutes(&all, true) {
        return Some(Wish::Timer(many));
    }
    if TIMER.contains(&first) {
        let rest: Vec<String> = rest
            .into_iter()
            .filter(|word| !["de", "of", "atras", "for", "von"].contains(&word.as_str()))
            .collect();
        if let Some(many) = minutes(&rest, false) {
            return Some(Wish::Timer(many));
        }
    }
    let said = sense::moment(text, now);
    if let Some((when, what)) = said.as_ref().filter(|(when, _)| when.days.is_empty()) {
        if TIMER.contains(&plain(what).as_str()) {
            let minutes = (when.ms(now) - now.ms + 59_999) / 60_000;
            return (1..=180).contains(&minutes).then_some(Wish::Timer(minutes));
        }
        if let Some(does) = does(what, apps).filter(|_| when.at.is_some()) {
            return Some(Wish::At(does, when.ms(now)));
        }
    }
    let (when, what) = match said {
        Some((when, what)) => (Some(when), what),
        None => (None, text.to_string()),
    };
    let mut parts: Vec<&str> = what.split_whitespace().collect();
    let asked = parts.first().is_some_and(|word| {
        let word = plain(word);
        let word = word.split('-').next().unwrap_or("").trim_end_matches(':');
        REMIND.contains(&word)
    });
    if asked {
        parts.remove(0);
        while parts.len() > 1 && JOINS.contains(&plain(parts[0]).as_str()) {
            parts.remove(0);
        }
    }
    let task = parts.join(" ");
    let task = task.trim();
    if task.chars().count() < 2 || !(asked || when.is_some()) {
        return None;
    }
    let mut letters = task.chars();
    let big = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect());
    Some(Wish::Task(big.unwrap_or_default(), when))
}

/// How a moment is told: "Today 19:05", "Tue 10:30".
pub(crate) fn when(at: i64, now: &Now, words: &Words) -> String {
    let minutes = i64::from(now.hour) * 60 + i64::from(now.minute);
    let start = now.ms - i64::from(now.second) * 1000 - minutes * 60_000;
    let far = (at - start).div_euclid(86_400_000);
    let of_day = (at - start).rem_euclid(86_400_000) / 60_000;
    let clock = format!("{}:{:02}", of_day / 60, of_day % 60);
    let today = days_of(now.year.into(), now.month.into(), now.day.into());
    match far {
        0 => format!("{} {clock}", words.get("focus.today")),
        1 => format!("{} {clock}", words.get("remind.tomorrow")),
        _ => format!("{} {clock}", words.day_of(today + far)),
    }
}

impl Does {
    pub(crate) fn told(&self, words: &Words) -> (&'static str, String) {
        let (glyph, key) = match self {
            Self::Mute => ("volume-x", "launcher.mute"),
            Self::Unmute => ("volume", "launcher.unmute"),
            Self::Lock => ("lock", "launcher.lock"),
            Self::Sleep => ("moon", "launcher.sleep"),
            Self::Quiet => ("moon", "launcher.dndOn"),
            Self::Loud => ("bell", "launcher.dndOff"),
            Self::Music => ("media:pause", "wish.pause"),
            Self::Open(name, _) => return ("external", words.with("wish.open", "name", name)),
        };
        (glyph, words.get(key).into())
    }
    /// It takes the PC out of the person's hands: it is said a moment before.
    pub(crate) fn warns(&self) -> bool {
        matches!(self, Self::Lock | Self::Sleep)
    }
}

impl Wish {
    /// Its glyph, what it does and what more there is to say of it.
    pub(crate) fn told(&self, words: &Words, now: &Now) -> (&'static str, String, String) {
        match self {
            Self::At(does, at) => {
                let (glyph, name) = does.told(words);
                (glyph, name, when(*at, now, words))
            }
            Self::Volume(level) => {
                let says = words.with("wish.volume", "n", &level.to_string());
                ("volume", says, String::new())
            }
            Self::Timer(minutes) => {
                let says = words.with("wish.timer", "n", &minutes.to_string());
                ("timer", says, String::new())
            }
            Self::Task(text, at) => {
                let at = at
                    .as_ref()
                    .map(|at| super::chores::when(&at.bell(), now, words));
                let new = words.get("wish.task");
                let detail = at.map_or(new.to_string(), |at| format!("{new} · {at}"));
                ("bell", text.clone(), detail)
            }
            Self::Set(key, value) => {
                let name = tune_of(key).map_or("", |tune| words.get(tune.label));
                let says = match value.as_str() {
                    Some(value) if *key == "theme" => words.of("theme", value, "system").into(),
                    Some(value) => value.to_string(),
                    None => value.to_string(),
                };
                (
                    "settings",
                    format!("{name}: {says}"),
                    words.get("wish.set").into(),
                )
            }
        }
    }
    pub(crate) fn verb(&self) -> &'static str {
        match self {
            Self::Task(..) => "wish.add",
            _ => "wish.do",
        }
    }
}

// ───────────────────────── Settings, changed there ─────────────────────────

/// A setting that is changed where it is found.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Flag,
    /// From, to and by how much, and what it is counted in.
    Number(i64, i64, i64, &'static str),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Tune {
    pub key: &'static str,
    pub label: &'static str,
    pub page: &'static str,
    pub kind: Kind,
    /// What it is when nobody has changed it.
    pub usual: i64,
}
const fn tune(
    key: &'static str,
    label: &'static str,
    page: &'static str,
    kind: Kind,
    usual: i64,
) -> Tune {
    Tune {
        key,
        label,
        page,
        kind,
        usual,
    }
}
pub(crate) const TUNES: [Tune; 15] = [
    tune(
        "iconSize",
        "ap.iconSize",
        "appearance",
        Kind::Number(28, 80, 4, "px"),
        48,
    ),
    tune(
        "spacing",
        "ap.spacing",
        "appearance",
        Kind::Number(0, 20, 2, "px"),
        8,
    ),
    tune(
        "cornerRadius",
        "ap.radius",
        "appearance",
        Kind::Number(0, 24, 2, "px"),
        16,
    ),
    tune(
        "materialStrength",
        "dock.intensity",
        "appearance",
        Kind::Number(0, 100, 10, "%"),
        60,
    ),
    tune(
        "edgeGap",
        "be.edgeGap",
        "dock",
        Kind::Number(0, 72, 4, "px"),
        12,
    ),
    tune(
        "autoHideDelay",
        "be.hideDelay",
        "dock",
        Kind::Number(0, 2500, 250, "ms"),
        450,
    ),
    tune("theme", "ap.theme", "appearance", Kind::Flag, 1),
    tune("animations", "motion.title", "appearance", Kind::Flag, 1),
    tune("magnification", "be.magnify", "appearance", Kind::Flag, 0),
    tune("showLabels", "be.showLabels", "appearance", Kind::Flag, 1),
    tune(
        "showIndicators",
        "be.showIndicators",
        "appearance",
        Kind::Flag,
        1,
    ),
    tune("appTiles", "look.tiles", "appearance", Kind::Flag, 0),
    tune(
        "hideInFullscreen",
        "be.hideInFullscreen",
        "dock",
        Kind::Flag,
        1,
    ),
    tune("focusIfRunning", "be.focusRunning", "dock", Kind::Flag, 1),
    tune("alwaysOnTop", "be.alwaysOnTop", "dock", Kind::Flag, 1),
];
pub(crate) fn tune_of(key: &str) -> Option<&'static Tune> {
    TUNES.iter().find(|tune| tune.key == key)
}

impl Tune {
    /// Of the dark there is a wish: here it is only a switch of what is on.
    fn offered(&self) -> bool {
        self.key != "theme"
    }
    pub(crate) fn on(&self, value: &Value) -> bool {
        value.as_bool().unwrap_or(self.usual != 0)
    }
    pub(crate) fn number(&self, value: &Value) -> i64 {
        value
            .as_f64()
            .map_or(self.usual, |value| value.round() as i64)
    }
    pub(crate) fn told(&self, value: &Value) -> String {
        match self.kind {
            Kind::Number(.., unit) => format!("{} {unit}", self.number(value)),
            Kind::Flag => String::new(),
        }
    }
    /// One step more, or less.
    pub(crate) fn step(&self, value: &Value, by: i64) -> Value {
        match self.kind {
            Kind::Flag => (!self.on(value)).into(),
            Kind::Number(from, to, step, _) => {
                (self.number(value) + by * step).clamp(from, to).into()
            }
        }
    }
}

/// The settings these words are about, the likeliest first.
pub(crate) fn tunes(query: &str, words: &Words) -> Vec<&'static Tune> {
    if plain(query).chars().filter(|c| !c.is_whitespace()).count() < 4 {
        return Vec::new();
    }
    let few = list(query);
    let small = |word: &&String| {
        !SMALL.contains(&word.as_str()) && !["de", "of", "der"].contains(&word.as_str())
    };
    let few: Vec<&str> = few.iter().filter(small).map(String::as_str).collect();
    let found = super::prefs::find(&few.join(" "), words);
    let of = |(label, _): &(String, &str)| {
        let named = |tune: &&Tune| words.get(tune.label) == label && tune.offered();
        TUNES.iter().find(named)
    };
    let mut all: Vec<&Tune> = found.iter().filter_map(of).collect();
    all.truncate(2);
    all
}

// ─────────────────────────── With OpenCode ───────────────────────────

pub(crate) const RULES: &str = "The person wrote \"text\" in the search box of the dock. Work out the \
    one thing they want done and answer with ONE of these objects: \
    {\"act\":\"later\",\"does\":\"mute|unmute|lock|sleep|quiet|loud|music|open\",\"app\":\"only for open: its \
    name\",\"date\":\"YYYY-MM-DD\",\"at\":\"HH:MM\"} for something to do at a time (quiet is do not disturb, \
    loud is its end); {\"act\":\"volume\",\"level\":0-100}; {\"act\":\"timer\",\"minutes\":1-180}; \
    {\"act\":\"task\",\"title\":\"short, in their language\",\"date\":\"YYYY-MM-DD\",\"at\":\"HH:MM\"} to remember \
    something (leave date and at out when no time is said); \
    {\"act\":\"set\",\"key\":\"one of settings\",\"value\":the new value within its limits}. \"now\" is their \
    clock. If they want a text written for them (a reply, a message, an email), answer \
    {\"act\":\"write\"}. If it is a question, talk, or anything about arranging the apps of the dock, \
    answer {\"act\":\"talk\"}.";

/// What goes with the question: what was written, the hour and what can be set.
pub(crate) fn asks(text: &str, now: &Now, settings: &Value) -> Value {
    let one = |tune: &Tune| {
        let limits = match tune.kind {
            Kind::Number(from, to, _, unit) => json!([from, to, unit]),
            Kind::Flag if tune.key == "theme" => json!(["system", "light", "dark"]),
            Kind::Flag => json!([true, false]),
        };
        (
            tune.key.to_string(),
            json!({ "now": settings[tune.key], "may": limits }),
        )
    };
    let set: serde_json::Map<String, Value> = TUNES.iter().map(one).collect();
    json!({
        "text": text,
        "now": format!("{} {:02}:{:02}", now.date(), now.hour, now.minute),
        "settings": set,
    })
}

fn date(text: &str) -> Option<i64> {
    let mut parts = text.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let there = days_of(year, month, day);
    (super::words::civil(there) == (year, month as u32, day as u32)).then_some(there)
}

/// Its answer, made one of the wishes there are. None: it is for the talk.
pub(crate) fn answered(answer: &Value, now: &Now, apps: &[(String, String)]) -> Option<Wish> {
    let text = |key: &str| crate::assistant::help::text_of(answer, key, 120);
    let today = days_of(now.year.into(), now.month.into(), now.day.into());
    let at = || {
        let at = super::chores::time_of(&text("at")?)?;
        let (hours, minutes) = at.split_once(':')?;
        Some((hours.parse().ok()?, minutes.parse().ok()?))
    };
    let moment = || {
        let at = at();
        let day = text("date").and_then(|text| date(&text));
        (at.is_some() || day.is_some()).then(|| Moment {
            day: day.unwrap_or(today),
            at,
            days: Vec::new(),
        })
    };
    let ahead = |when: &Moment| {
        let at = when.ms(now);
        (at > now.ms && at < now.ms + 370 * 86_400_000).then_some(at)
    };
    match answer["act"].as_str()? {
        "later" => {
            let does = match answer["does"].as_str()? {
                "mute" => Does::Mute,
                "unmute" => Does::Unmute,
                "lock" => Does::Lock,
                "sleep" => Does::Sleep,
                "quiet" => Does::Quiet,
                "loud" => Does::Loud,
                "music" => Does::Music,
                "open" => {
                    let (name, path) = app_named(&text("app")?, apps)?;
                    Does::Open(name, path)
                }
                _ => return None,
            };
            let when = moment().filter(|when| when.at.is_some())?;
            Some(Wish::At(does, ahead(&when)?))
        }
        "volume" => {
            let level = answer["level"]
                .as_f64()
                .filter(|level| (0.0..=100.0).contains(level))?;
            Some(Wish::Volume(level.round() as u32))
        }
        "timer" => {
            let minutes = answer["minutes"].as_f64()?.round() as i64;
            (1..=180).contains(&minutes).then_some(Wish::Timer(minutes))
        }
        "task" => {
            let when = moment();
            // One of the past is a mistake: it is kept with no bell.
            let when = when.filter(|when| ahead(when).is_some());
            Some(Wish::Task(text("title")?.replace('\n', " "), when))
        }
        "set" => {
            let tune = tune_of(answer["key"].as_str()?)?;
            let value = &answer["value"];
            let value = match tune.kind {
                Kind::Flag if tune.key == "theme" => {
                    let name = value.as_str()?;
                    ["system", "light", "dark"]
                        .contains(&name)
                        .then(|| name.into())?
                }
                Kind::Flag => value.as_bool()?.into(),
                Kind::Number(from, to, ..) => {
                    (value.as_f64()?.round() as i64).clamp(from, to).into()
                }
            };
            Some(Wish::Set(tune.key, value))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    /// Sunday the 27th of December of 2026, at 16:20.
    const NOW: Now = Now {
        year: 2026,
        month: 12,
        day: 27,
        weekday: 0,
        hour: 16,
        minute: 20,
        second: 0,
        ms: 1_798_388_400_000,
    };
    fn apps() -> Vec<(String, String)> {
        ["Spotify", "Word", "WordPad", "Discord"]
            .map(|name| (name.to_string(), format!("C:/{name}.exe")))
            .to_vec()
    }
    fn wish(text: &str) -> Option<Wish> {
        read(text, &NOW, &apps())
    }
    fn later(text: &str) -> (Does, i64) {
        match wish(text) {
            Some(Wish::At(does, at)) => (does, (at - NOW.ms) / 60_000),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn something_is_done_at_its_hour() {
        for (text, does, minutes) in [
            ("silenciar en 20 min", Does::Mute, 20),
            ("silencia el PC a las 19:05", Does::Mute, 165),
            ("suspender el ordenador a las 23:00", Does::Sleep, 400),
            ("lock the pc in 5 minutes", Does::Lock, 5),
            ("no molestar a las 17h", Does::Quiet, 40),
            ("couper le son dans 10 min", Does::Mute, 10),
            ("PC sperren in 15 Minuten", Does::Lock, 15),
            ("pausar a música em 30 min", Does::Music, 30),
        ] {
            assert_eq!(later(text), (does, minutes), "{text}");
        }
        let (does, at) = later("abrir word a las 5 de la tarde");
        assert_eq!(
            (does, at),
            (Does::Open("Word".into(), "C:/Word.exe".into()), 40)
        );
        // With no hour it is one of the things that are done at once already.
        assert_eq!(wish("silenciar"), None);
    }

    #[test]
    fn a_task_keeps_its_words_and_its_hour() {
        let task = |text: &str| match wish(text) {
            Some(Wish::Task(name, when)) => (name, when.map(|when| when.time())),
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(
            task("gimnasio a las 8"),
            ("Gimnasio".into(), Some("20:00".into()))
        );
        assert_eq!(
            task("Recuérdame llamar a Ana mañana a las 9"),
            ("Llamar a Ana".into(), Some("09:00".into()))
        );
        assert_eq!(task("remind me to buy milk"), ("Buy milk".into(), None));
        assert_eq!(
            task("rappelle-moi de payer le loyer"),
            ("Payer le loyer".into(), None)
        );
        assert_eq!(
            task("Erinnere mich an Müll in 2 Stunden"),
            ("Müll".into(), Some("18:20".into()))
        );
        for text in ["word", "comprar 8 huevos", "a", "", "photoshop 2024"] {
            assert_eq!(wish(text), None, "{text}");
        }
    }

    #[test]
    fn what_is_said_with_a_number_is_done() {
        assert_eq!(wish("volumen 40"), Some(Wish::Volume(40)));
        assert_eq!(wish("volume at 35%"), Some(Wish::Volume(35)));
        assert_eq!(wish("volumen 400"), None);
        for text in [
            "25 min",
            "temporizador de 25",
            "timer in 25 minutes",
            "Fokus 25 Minuten",
        ] {
            assert_eq!(wish(text), Some(Wish::Timer(25)), "{text}");
        }
        assert_eq!(wish("modo oscuro"), Some(Wish::Set("theme", "dark".into())));
        assert_eq!(
            wish("helles Design"),
            Some(Wish::Set("theme", "light".into()))
        );
    }

    #[test]
    fn a_setting_is_found_and_goes_a_step() {
        let icon = tunes("tamaño de los iconos", words("es"))[0];
        assert_eq!(
            (icon.key, icon.told(&json!(56))),
            ("iconSize", "56 px".into())
        );
        assert_eq!(icon.step(&json!(56), 1), json!(60));
        assert_eq!(icon.step(&json!(80), 1), json!(80));
        assert_eq!(icon.step(&Value::Null, -1), json!(44));
        let motion = tunes("animaciones", words("es"))[0];
        assert_eq!(
            (motion.key, motion.step(&Value::Null, 1)),
            ("animations", json!(false))
        );
        assert!(tunes("ico", words("es")).is_empty(), "that is an app");
        for lang in ["en", "es", "pt", "fr", "de"] {
            for tune in TUNES {
                assert!(
                    !words(lang).get(tune.label).is_empty(),
                    "{lang} {}",
                    tune.key
                );
                assert!(crate::assistant::may_change(tune.key), "{}", tune.key);
            }
        }
    }

    #[test]
    fn of_an_answer_only_what_booki_can_do_is_taken() {
        let took = |answer: Value| answered(&answer, &NOW, &apps());
        assert_eq!(
            took(json!({ "act": "later", "does": "sleep", "at": "23:30" })),
            Some(Wish::At(Does::Sleep, NOW.ms + 430 * 60_000))
        );
        assert_eq!(
            took(json!({ "act": "later", "does": "sleep", "at": "9:00" })),
            None,
            "it is gone"
        );
        assert_eq!(
            took(json!({ "act": "later", "does": "format", "at": "23:00" })),
            None
        );
        assert_eq!(
            took(json!({ "act": "later", "does": "open", "app": "cmd.exe /c", "at": "23:00" })),
            None
        );
        assert_eq!(
            took(json!({ "act": "set", "key": "iconSize", "value": 900 })),
            Some(Wish::Set("iconSize", json!(80)))
        );
        assert_eq!(
            took(json!({ "act": "set", "key": "assistantGlobal", "value": true })),
            None
        );
        assert_eq!(took(json!({ "act": "volume", "level": -4 })), None);
        let Some(Wish::Task(name, when)) = took(
            json!({ "act": "task", "title": "Dentista", "date": "2026-12-29", "at": "10:00" }),
        ) else {
            panic!("a task");
        };
        assert_eq!(
            (name.as_str(), when.unwrap().time().as_str()),
            ("Dentista", "10:00")
        );
        assert_eq!(took(json!({ "act": "talk" })), None);
        let about = asks("x", &NOW, &json!({ "iconSize": 48 }));
        assert_eq!(about["settings"]["iconSize"]["now"], 48);
        assert_eq!(about["settings"].as_object().unwrap().len(), TUNES.len());
    }

    #[test]
    fn every_wish_is_told_in_every_language() {
        for lang in ["en", "es", "pt", "fr", "de"] {
            let words = words(lang);
            for text in [
                "silenciar en 20 min",
                "volumen 40",
                "25 min",
                "gym at 8",
                "dark mode",
            ] {
                let (glyph, name, detail) = wish(text).unwrap().told(words, &NOW);
                let all = format!("{name}{detail}");
                assert!(
                    !glyph.is_empty() && !name.is_empty() && !all.contains(['{', '}']),
                    "{lang} {all}"
                );
            }
        }
        assert_eq!(when(NOW.ms + 86_400_000, &NOW, words("es")), "Mañana 16:20");
    }

    #[test]
    fn nothing_that_is_written_can_end_the_dock() {
        let all = [
            "mute in 20 min",
            "gimnasio a las 8:30 mañana",
            "open Spotify and Word",
            "tamaño 40",
        ];
        let apps = apps();
        crate::util::batter::texts(&all, |text| {
            read(text, &NOW, &apps);
            tunes(text, words("es"));
            date(text);
        });
        let answer = json!({ "do": "remind", "text": "x", "at": "09:30", "date": "2026-12-28", "app": "Word",
            "minutes": 9, "days": [1], "set": "iconSize", "to": 40 });
        crate::util::batter::values(&answer, |answer| drop(answered(answer, &NOW, &apps)));
    }
}
