//! What a few words of a person mean, worked out here and with nobody's help:
//! when something is ("gym at 8", "mañana a las 9:30", "jeden Montag 10 Uhr").
//! The five languages are read at once: who writes in one mixes another.
use super::words::{civil, days_of, Now};
use crate::util::plain;
use serde_json::{json, Value};

/// When something is: a day, an hour if it was said, and the days it comes
/// back on (0 is Sunday).
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Moment {
    /// Days since 1970, as `words::days_of` counts them.
    pub day: i64,
    pub at: Option<(u8, u8)>,
    pub days: Vec<u8>,
}

const NUMBERS: [(&str, u32); 14] = [
    ("un", 1),
    ("una", 1),
    ("uma", 1),
    ("une", 1),
    ("an", 1),
    ("a", 1),
    ("one", 1),
    ("einer", 1),
    ("dos", 2),
    ("two", 2),
    ("zwei", 2),
    ("deux", 2),
    ("tres", 3),
    ("three", 3),
];
const WEEK: [&[&str]; 7] = [
    &[
        "domingo", "domingos", "sunday", "sundays", "dimanche", "sonntag", "sun",
    ],
    &[
        "lunes", "monday", "mondays", "segunda", "segundas", "lundi", "montag", "mon",
    ],
    &[
        "martes", "tuesday", "tuesdays", "terca", "tercas", "mardi", "dienstag", "tue",
    ],
    &[
        "miercoles",
        "wednesday",
        "wednesdays",
        "quarta",
        "quartas",
        "mercredi",
        "mittwoch",
        "wed",
    ],
    &[
        "jueves",
        "thursday",
        "thursdays",
        "quinta",
        "quintas",
        "jeudi",
        "donnerstag",
        "thu",
    ],
    &[
        "viernes", "friday", "fridays", "sexta", "sextas", "vendredi", "freitag", "fri",
    ],
    &[
        "sabado",
        "sabados",
        "saturday",
        "saturdays",
        "samedi",
        "samstag",
        "sat",
    ],
];
const MONTHS: [&[&str]; 12] = [
    &["enero", "january", "janeiro", "janvier", "januar"],
    &["febrero", "february", "fevereiro", "fevrier", "februar"],
    &["marzo", "march", "marco", "mars", "marz"],
    &["abril", "april", "avril"],
    &["mayo", "may", "maio", "mai"],
    &["junio", "june", "junho", "juin", "juni"],
    &["julio", "july", "julho", "juillet", "juli"],
    &["agosto", "august", "aout"],
    &["septiembre", "september", "setembro", "septembre"],
    &["octubre", "october", "outubro", "octobre", "oktober"],
    &["noviembre", "november", "novembro", "novembre"],
    &["diciembre", "december", "dezembro", "decembre", "dezember"],
];

struct Word<'a> {
    /// As it is written, and with neither capitals nor marks.
    as_is: &'a str,
    plain: String,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let one = |word| Word {
        as_is: word,
        plain: plain(word)
            .trim_matches(|c: char| ",;.!?¿¡()".contains(c))
            .to_string(),
    };
    text.split_whitespace().map(one).collect()
}

fn is(word: Option<&Word>, any: &[&str]) -> bool {
    word.is_some_and(|word| any.contains(&word.plain.as_str()))
}
fn number(word: &str) -> Option<u32> {
    let known = NUMBERS.iter().find(|(name, _)| *name == word);
    word.parse().ok().or(known.map(|(_, number)| *number))
}
fn weekday(word: Option<&Word>) -> Option<u8> {
    let word = word?.plain.trim_end_matches("-feira");
    let at = WEEK.iter().position(|names| names.contains(&word))?;
    Some(at as u8)
}

/// How sure an hour is of its half of the day.
#[derive(Clone, Copy, PartialEq)]
enum Half {
    /// "17:30", "08h": as a clock says it.
    Clock,
    /// "at 8": the next one there is that is not of the night.
    Any,
    Morning,
    Evening,
}
type Hour = (u8, u8, Half);

/// "8", "8:30", "8h", "8h30", "8.30", "8pm": an hour by itself, and whether it
/// can be nothing else.
fn hour(word: &str) -> Option<(Hour, bool)> {
    let (word, half) = match word {
        _ if word.ends_with("pm") => (&word[..word.len() - 2], Half::Evening),
        _ if word.ends_with("am") => (&word[..word.len() - 2], Half::Morning),
        _ => (word, Half::Any),
    };
    let digits =
        |text: &str| (1..=2).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let mark = word.find([':', '.', 'h']);
    let (hours, minutes) = match mark {
        Some(at) => (&word[..at], &word[at + 1..]),
        None => (word, ""),
    };
    // "2.0" is a version.
    let whole = mark.is_some_and(|at| word.as_bytes()[at] == b'h') && minutes.is_empty();
    if !digits(hours) || !(minutes.len() == 2 && digits(minutes) || minutes.is_empty()) {
        return None;
    }
    if mark.is_some() && minutes.is_empty() && !whole {
        return None;
    }
    let (hours, least) = (hours.parse::<u8>().ok()?, minutes.parse().unwrap_or(0));
    if hours > 23 || least > 59 || (half != Half::Any && hours > 12) {
        return None;
    }
    let sure = mark.is_some() || half != Half::Any;
    let half = match half {
        Half::Any if mark.is_some() || hours > 12 => Half::Clock,
        half => half,
    };
    Some(((hours, least, half), sure))
}

/// What goes after an hour and says more of it. How many words it takes.
fn after(all: &[Word], (hours, minutes, half): Hour) -> (Hour, usize) {
    let (mut minutes, mut half, mut at) = (minutes, half, 0);
    if is(
        all.first(),
        &["uhr", "horas", "heures", "o'clock", "oclock"],
    ) {
        at += 1;
    }
    if is(all.get(at), &["y", "e", "et"]) {
        let more = match all.get(at + 1).map(|word| word.plain.as_str()) {
            Some("media" | "meia" | "demie") => 30,
            Some("cuarto" | "quarto" | "quart") => 15,
            _ => 0,
        };
        if more > 0 {
            (minutes, at) = (more, at + 2);
        }
    }
    let told = |word: Option<&Word>| {
        let word = word?.plain.as_str();
        Some(match word {
            "am" | "manana" | "manha" | "matin" | "morgens" | "morning" | "madrugada" | "fruh" => {
                Half::Morning
            }
            "pm" | "tarde" | "noche" | "noite" | "soir" | "abends" | "evening" | "nachmittags"
            | "afternoon" | "nachts" | "apres-midi" => Half::Evening,
            _ => return None,
        })
    };
    let joins = is(all.get(at), &["de", "da", "du", "in", "por", "am", "a"]);
    let twice = joins && is(all.get(at + 1), &["la", "the", "a", "l"]);
    let skip = usize::from(joins) + usize::from(twice);
    // "am Montag" says nothing of the hour, and "8 am" does.
    if skip > 0 && told(all.get(at + skip)).is_some() {
        half = told(all.get(at + skip)).unwrap_or(half);
        at += skip + 1;
    } else if weekday(all.get(at + 1)).is_none() {
        if let Some(said) = told(all.get(at)) {
            (half, at) = (said, at + 1);
        }
    }
    if half != Half::Clock && hours > 12 {
        half = Half::Clock;
    }
    ((hours, minutes, half), at)
}

/// The hour that is meant, and in how many days it is, when no day was said.
fn meant((hours, minutes, half): Hour, now: Option<(u8, u8)>) -> (i64, (u8, u8)) {
    let late = (hours % 12) + 12;
    let ahead = |hours: u8| now.is_none_or(|now| (hours, minutes) > now);
    let hours = match half {
        Half::Clock => hours,
        Half::Morning => hours % 12,
        Half::Evening => late,
        // Of another day: nobody gets up at five to go to the dentist.
        Half::Any if now.is_none() => {
            if (1..7).contains(&hours) {
                late
            } else {
                hours
            }
        }
        Half::Any => match hours {
            7..=12 if ahead(hours) => hours,
            _ if ahead(late) && late < 24 && hours > 0 => late,
            1..7 => late,
            _ => hours,
        },
    };
    (i64::from(!ahead(hours)), (hours, minutes))
}

/// When it is, and what is left of the words without that. None when nothing
/// in them says when.
pub(crate) fn moment(text: &str, now: &Now) -> Option<(Moment, String)> {
    const IN: [&str; 4] = ["en", "in", "dans", "em"];
    const AT: [&str; 10] = [
        "a", "at", "as", "um", "para", "for", "sobre", "vers", "gegen", "la",
    ];
    const EVERY: [&str; 9] = [
        "cada", "every", "each", "toda", "todo", "chaque", "jeden", "jede", "todos",
    ];
    let all = words(text);
    let mut taken = vec![false; all.len()];
    let today = days_of(now.year.into(), now.month.into(), now.day.into());
    let (mut day, mut hours, mut days): (Option<i64>, Option<Hour>, Vec<u8>) =
        (None, None, Vec::new());
    let mut soon: Option<i64> = None;
    let mut at = 0;
    while at < all.len() {
        let from = at;
        let word = |more: usize| all.get(from + more);
        let plain = all[at].plain.as_str();
        // In a while.
        if IN.contains(&plain) && soon.is_none() {
            let half = is(word(1), &["media", "half", "meia"]);
            let many = word(1).and_then(|word| {
                let text = word.plain.as_str();
                let letters = text
                    .find(|c: char| !c.is_ascii_digit())
                    .filter(|at| *at > 0);
                match letters {
                    // "20min", all in one.
                    Some(at) => Some((text[..at].parse().ok()?, &text[at..], 1)),
                    None => Some((number(text)?, "", 2)),
                }
            });
            let unit = |name: &str| match name {
                "min" | "mins" | "m" | "minuto" | "minutos" | "minute" | "minutes" | "minuten" => 1,
                "h" | "hora" | "horas" | "hour" | "hours" | "heure" | "heures" | "stunde"
                | "stunden" | "std" => 60,
                "dia" | "dias" | "day" | "days" | "jour" | "jours" | "tag" | "tagen" => 1440,
                _ => 0,
            };
            if half {
                let skip = if is(word(2), &["an", "a"]) { 3 } else { 2 };
                if word(skip).is_some_and(|word| unit(&word.plain) == 60) {
                    soon = Some(30);
                    at += skip + 1;
                }
            } else if let Some((many, name, skip)) = many {
                let name = if name.is_empty() {
                    word(2).map_or("", |word| word.plain.as_str())
                } else {
                    name
                };
                let each = unit(name);
                if each > 0 && many > 0 && many < 1000 {
                    soon = Some(i64::from(many) * each);
                    at += skip + 1;
                }
            }
        }
        // Again and again.
        if at == from && EVERY.contains(&plain) {
            let skip = 1 + usize::from(is(word(1), &["los", "os", "as", "les"]));
            if is(word(skip), &["dia", "dias", "day", "jour", "jours", "tag"]) {
                days = (0..7).collect();
                at += skip + 1;
            } else if let Some(one) = weekday(word(skip)) {
                days.push(one);
                at += skip + 1;
            }
        }
        if at == from && plain == "tous" && is(word(1), &["les"]) && is(word(2), &["jours"]) {
            days = (0..7).collect();
            at += 3;
        }
        // A day.
        if at == from && day.is_none() && days.is_empty() {
            let skip = usize::from(
                [
                    "el", "on", "am", "le", "na", "no", "this", "este", "proximo", "next",
                ]
                .contains(&plain),
            );
            let after_tomorrow = plain == "pasado" && is(word(1), &["manana"])
                || plain == "depois" && is(word(1), &["de"]) && is(word(2), &["amanha"]);
            if after_tomorrow {
                day = Some(today + 2);
                at += if plain == "pasado" { 2 } else { 3 };
            } else if ["hoy", "today", "hoje", "heute", "aujourd'hui", "tonight"].contains(&plain) {
                day = Some(today);
                at += 1;
            } else if ["manana", "tomorrow", "amanha", "demain", "morgen"].contains(&plain) {
                day = Some(today + 1);
                at += 1;
            } else if ["ubermorgen", "apres-demain"].contains(&plain) {
                day = Some(today + 2);
                at += 1;
            } else if let Some(one) = weekday(word(skip)) {
                let far = (i64::from(one) - i64::from(now.weekday)).rem_euclid(7);
                day = Some(today + if far == 0 { 7 } else { far });
                at += skip + 1;
            } else if let Some(date) = word(skip).and_then(|word| word.plain.parse::<i64>().ok()) {
                let skip = skip + 1;
                let skip = skip + usize::from(is(word(skip), &["de", "of"]));
                let month = word(skip).and_then(|word| {
                    let own = |names: &&[&str]| names.contains(&word.plain.as_str());
                    MONTHS.iter().position(own)
                });
                if let Some(month) = month.filter(|_| (1..=31).contains(&date)) {
                    let this = days_of(now.year.into(), month as i64 + 1, date);
                    let next = days_of(i64::from(now.year) + 1, month as i64 + 1, date);
                    let there = if this >= today { this } else { next };
                    // The 31st of a month that has none is no day.
                    if civil(there).2 == date as u32 {
                        day = Some(there);
                        at += skip + 1;
                    }
                }
            }
        }
        // An hour.
        if at == from && hours.is_none() {
            let led = AT.contains(&plain);
            let skip = if led {
                1 + usize::from(is(word(1), &["las", "la", "as", "les"]))
            } else {
                0
            };
            if let Some((said, sure)) = word(skip).and_then(|word| hour(&word.plain)) {
                let (told, more) = after(&all[at + skip + 1..], said);
                if sure || led || more > 0 {
                    hours = Some(told);
                    at += skip + 1 + more;
                }
            }
        }
        if at == from {
            at += 1;
        } else {
            taken[from..at.min(all.len())].fill(true);
        }
    }
    let clock = (now.hour, now.minute);
    let moment = if let Some(minutes) = soon {
        let then = i64::from(now.hour) * 60 + i64::from(now.minute) + minutes;
        let left = then.rem_euclid(1440);
        Moment {
            day: today + then.div_euclid(1440),
            at: Some(((left / 60) as u8, (left % 60) as u8)),
            days: Vec::new(),
        }
    } else {
        if day.is_none() && hours.is_none() && days.is_empty() {
            return None;
        }
        let of_today = day.is_none_or(|day| day == today) && days.is_empty();
        let (later, at) = match hours {
            Some(hours) => {
                let (later, at) = meant(hours, of_today.then_some(clock));
                (later, Some(at))
            }
            None => (0, None),
        };
        let later = if day.is_none() && of_today { later } else { 0 };
        Moment {
            day: day.unwrap_or(today) + later,
            at,
            days,
        }
    };
    // "el", "a" or "at" left alone by what was taken after them.
    let mut rest: Vec<&str> = Vec::new();
    for (nth, word) in all.iter().enumerate() {
        if !taken[nth] {
            rest.push(word.as_is);
        }
    }
    let loose = |word: &&str| {
        let word = crate::util::plain(word);
        [
            "a", "el", "la", "at", "on", "para", "um", "am", "le", "-", "·", ":",
        ]
        .contains(&word.as_str())
    };
    while rest.last().is_some_and(loose) {
        rest.pop();
    }
    let rest = rest.join(" ");
    let rest = rest.trim_matches(|c: char| c == ',' || c == ':' || c == '-' || c.is_whitespace());
    Some((moment, rest.into()))
}

impl Moment {
    /// "09:30", or the morning of a day when no hour was said.
    pub(crate) fn time(&self) -> String {
        let (hours, minutes) = self.at.unwrap_or((9, 0));
        format!("{hours:02}:{minutes:02}")
    }
    /// How the widget of the tasks keeps it.
    pub(crate) fn bell(&self) -> Value {
        let (year, month, day) = civil(self.day);
        json!({ "at": self.time(), "days": self.days, "date": format!("{year:04}-{month:02}-{day:02}") })
    }
    /// In milliseconds since 1970, by the clock of the PC.
    pub(crate) fn ms(&self, now: &Now) -> i64 {
        let today = days_of(now.year.into(), now.month.into(), now.day.into());
        let (hours, minutes) = self.at.unwrap_or((9, 0));
        let then = (self.day - today) * 1440 + i64::from(hours) * 60 + i64::from(minutes);
        let is = i64::from(now.hour) * 60 + i64::from(now.minute);
        now.ms - i64::from(now.second) * 1000 + (then - is) * 60_000
    }
}

/// What was copied, by how it is written.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum What {
    /// Its address, and whether there is something to download there.
    Link(String, bool),
    Mail(String),
    Colour(crate::colour::Rgb),
    /// It says when something is.
    When(Moment, String),
    /// A file or a folder of this PC.
    Path(String),
    Text,
}

const FILMS: [&str; 9] = [
    "youtube.com",
    "youtu.be",
    "vimeo.com",
    "tiktok.com",
    "twitch.tv",
    "instagram.com",
    "soundcloud.com",
    "x.com",
    "twitter.com",
];

fn colour(text: &str) -> Option<crate::colour::Rgb> {
    let lower = text.to_lowercase();
    if let Some(inside) = lower
        .strip_prefix("rgb(")
        .and_then(|text| text.strip_suffix(')'))
    {
        let parts: Vec<u8> = inside
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        return parts.try_into().ok();
    }
    let code = lower.strip_prefix('#')?;
    let hex = code.bytes().all(|b| b.is_ascii_hexdigit());
    let whole = match code.len() {
        3 => code.chars().flat_map(|c| [c, c]).collect(),
        6 => code.to_string(),
        _ => return None,
    };
    hex.then(|| crate::colour::parse(&format!("#{whole}")))?
}

pub(crate) fn what(text: &str, now: &Now) -> What {
    let text = text.trim();
    let one = !text.contains(char::is_whitespace);
    if text.is_empty() || text.len() > 2_000 {
        return What::Text;
    }
    let lower = text.to_lowercase();
    if one && (lower.starts_with("https://") || lower.starts_with("http://")) {
        let host = lower.split('/').nth(2).unwrap_or("");
        if !host.contains('.') {
            return What::Text;
        }
        let host = host.strip_prefix("www.").unwrap_or(host);
        let is = |site: &&str| host == *site || host.ends_with(&format!(".{site}"));
        return What::Link(text.into(), FILMS.iter().any(is));
    }
    if one {
        let parts: Vec<&str> = text.split('@').collect();
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_alphanumeric() || ".-_+".contains(c))
        };
        if let [name, place] = parts[..] {
            let ends = place.rsplit('.').next().unwrap_or("");
            if plain(name) && plain(place) && place.contains('.') && ends.len() >= 2 {
                return What::Mail(text.into());
            }
        }
    }
    if let Some(colour) = colour(text) {
        return What::Colour(colour);
    }
    let bytes = text.as_bytes();
    let disk = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let bare = text.trim_matches('"');
    if disk && matches!(bytes[2], b'\\' | b'/') && !text.contains('\n') {
        return What::Path(bare.into());
    }
    if text.chars().count() <= 140 && !text.contains('\n') {
        if let Some((when, rest)) = moment(text, now).filter(|(when, _)| when.at.is_some()) {
            if rest.chars().count() > 2 {
                return What::When(when, rest);
            }
        }
    }
    What::Text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sunday the 27th of December of 2026, at 16:20.
    const NOW: Now = Now {
        year: 2026,
        month: 12,
        day: 27,
        weekday: 0,
        hour: 16,
        minute: 20,
        second: 10,
        ms: 1_798_388_410_000,
    };
    fn read(text: &str) -> (i64, String, Vec<u8>, String) {
        let today = days_of(2026, 12, 27);
        let (when, rest) = moment(text, &NOW).unwrap_or_else(|| panic!("nothing in {text}"));
        let at = when.at.map_or(String::new(), |_| when.time());
        (when.day - today, at, when.days, rest)
    }

    #[test]
    fn when_it_is_is_understood_in_every_language() {
        for (text, day, at, rest) in [
            ("gimnasio a las 8", 0, "20:00", "gimnasio"),
            ("Llamar a Ana 17:30", 0, "17:30", "Llamar a Ana"),
            (
                "Llamar a Ana a las 5 de la tarde",
                0,
                "17:00",
                "Llamar a Ana",
            ),
            ("mañana a las 8 dentista", 1, "08:00", "dentista"),
            ("dentista mañana a las 5", 1, "17:00", "dentista"),
            (
                "comprar pan a las 9 de la mañana",
                1,
                "09:00",
                "comprar pan",
            ),
            ("sacar la basura en 20 min", 0, "16:40", "sacar la basura"),
            ("sacar la basura en 20min", 0, "16:40", "sacar la basura"),
            (
                "revisar el horno en media hora",
                0,
                "16:50",
                "revisar el horno",
            ),
            ("vuelo el 3 de enero a las 7:45", 7, "07:45", "vuelo"),
            ("reunión el martes a las 10 y media", 2, "10:30", "reunión"),
            ("pasado mañana a las 21h cena", 2, "21:00", "cena"),
            ("gym at 8", 0, "20:00", "gym"),
            ("call Ana tomorrow at 9am", 1, "09:00", "call Ana"),
            ("pick up kids at 5:15 pm", 0, "17:15", "pick up kids"),
            ("stretch in an hour", 0, "17:20", "stretch"),
            ("lembrar da aula às 19h30", 0, "19:30", "lembrar da aula"),
            ("consulta na sexta às 14h", 5, "14:00", "consulta"),
            ("dîner demain à 20h", 1, "20:00", "dîner"),
            ("sport dans 30 minutes", 0, "16:50", "sport"),
            ("Arzt am Montag um 10 Uhr", 1, "10:00", "Arzt"),
            ("Müll morgen", 1, "", "Müll"),
        ] {
            let (is_day, is_at, _, is_rest) = read(text);
            assert_eq!(
                (is_day, is_at.as_str(), is_rest.as_str()),
                (day, at, rest),
                "{text}"
            );
        }
    }

    #[test]
    fn what_comes_back_says_its_days() {
        assert_eq!(read("cada lunes a las 9 basura").2, [1]);
        assert_eq!(read("todos los días a las 22:00 pastilla").2.len(), 7);
        assert_eq!(read("water the plants every sunday").2, [0]);
        assert_eq!(read("jeden Tag 8 Uhr Tabletten").2.len(), 7);
        let (when, _) = moment("todos os dias às 7h", &NOW).unwrap();
        assert_eq!(
            (when.bell()["at"].clone(), when.days.len()),
            ("07:00".into(), 7)
        );
    }

    #[test]
    fn what_says_no_time_is_not_taken_for_one() {
        for text in [
            "comprar 8 huevos",
            "version 2.0",
            "leer 1984",
            "in the park",
            "en casa",
            "may the force",
            "a la playa",
            "",
        ] {
            assert_eq!(moment(text, &NOW), None, "{text}");
        }
        // Another year for a day that is gone; and no day at all.
        assert_eq!(read("cumple 1 de marzo").0, 64);
        assert_eq!(moment("cita 31 de febrero", &NOW), None);
    }

    #[test]
    fn what_was_copied_is_told_by_how_it_is_written() {
        let is = |text: &str| what(text, &NOW);
        assert_eq!(
            is(" https://www.youtube.com/watch?v=1 "),
            What::Link("https://www.youtube.com/watch?v=1".into(), true)
        );
        assert_eq!(
            is("https://example.com/a"),
            What::Link("https://example.com/a".into(), false)
        );
        assert_eq!(
            is("https://notyoutube.com/a"),
            What::Link("https://notyoutube.com/a".into(), false)
        );
        assert_eq!(
            is("ana.p@example.com"),
            What::Mail("ana.p@example.com".into())
        );
        assert_eq!(
            (is("#3A86FF"), is("rgb(1, 2, 3)")),
            (What::Colour([0x3a, 0x86, 0xff]), What::Colour([1, 2, 3]))
        );
        assert_eq!(
            is("C:\\Users\\me\\a.txt"),
            What::Path("C:\\Users\\me\\a.txt".into())
        );
        assert!(
            matches!(is("Reunión martes 10:00"), What::When(when, rest) if when.time() == "10:00" && rest == "Reunión")
        );
        for text in [
            "",
            "hello",
            "#hashtag",
            "a@b",
            "http://",
            "rgb(900,1,1)",
            "#12345",
            "see you tomorrow",
            "17:30",
            "a: b",
        ] {
            assert_eq!(is(text), What::Text, "{text}");
        }
    }

    #[test]
    fn it_is_a_moment_of_the_clock() {
        let (when, _) = moment("en 20 min", &NOW).unwrap();
        assert_eq!(
            when.ms(&NOW) - NOW.ms,
            20 * 60_000 - 10_000,
            "at the minute"
        );
        let (night, _) = moment("in 9 hours", &NOW).unwrap();
        assert_eq!(
            (night.time().as_str(), night.ms(&NOW) > NOW.ms),
            ("01:20", true)
        );
    }
}
