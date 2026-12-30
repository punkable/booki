//! What the bar says and the glyphs it draws, copied from the pages' own
//! sources (scripts/bar-assets.mjs) so there is one of each.
use serde::Deserialize;
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dates {
    weekdays: Vec<String>,
    long_weekdays: Vec<String>,
    months: Vec<String>,
    long_months: Vec<String>,
    /// By themselves: some languages decline them after a day.
    month_names: Vec<String>,
    date: String,
    day_month: String,
    month_weekday: String,
    day_short: String,
    /// Bytes and what is a thousand times each, and what parts a number.
    units: Vec<String>,
    decimal: String,
    group: String,
    /// "AM" and "PM", where the day is told in halves.
    halves: Option<[String; 2]>,
    /// How long ago: now, and one and several minutes, hours and days.
    now: String,
    ago: [[String; 2]; 3],
}

#[derive(Deserialize)]
pub(crate) struct Words {
    /// In the program itself: only what is written with a bar before it, as a
    /// quote, is copied out.
    #[serde(borrow)]
    text: HashMap<&'static str, Cow<'static, str>>,
    dates: Dates,
}

/// A moment of the person's day, as the PC's clock has it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct Now {
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
    pub day: u8,
    /// 0 is Sunday.
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub ms: i64,
}

impl Now {
    /// Seconds from the time of the world to the PC's own.
    pub(crate) fn offset(&self) -> i64 {
        let days = days_of(self.year.into(), self.month.into(), self.day.into());
        let time =
            i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second);
        // Whole quarters of an hour: the two were not read at the same moment.
        let away = (days * 86_400 + time - self.ms / 1000) as f64;
        (away / 900.0).round() as i64 * 900
    }

    /// "2026-12-23", as tasks are ticked off.
    pub(crate) fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

pub(crate) fn words(language: &str) -> &'static Words {
    /// Each language, and its words once somebody reads it: nobody needs five.
    type Each = HashMap<&'static str, (&'static RawValue, OnceLock<Words>)>;
    static ALL: OnceLock<Each> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let all: HashMap<&str, &RawValue> = serde_json::from_str(include_str!("words.json"))
            .expect("the bar's words are well written");
        let shut = |(name, words)| (name, (words, OnceLock::new()));
        all.into_iter().map(shut).collect()
    });
    let (words, read) = all.get(language).unwrap_or_else(|| &all["en"]);
    read.get_or_init(|| {
        serde_json::from_str(words.get()).expect("the bar's words are well written")
    })
}

/// The other way: how many days after the first of 1970.
pub(crate) fn days_of(y: i64, m: i64, d: i64) -> i64 {
    let year = if m <= 2 { y - 1 } else { y };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The day some days after the first of 1970, as year, month and day.
pub(crate) fn civil(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = (of_year - (153 * shifted + 2) / 5 + 1) as u32;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    } as u32;
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// The glyphs a group can wear, by their names.
pub(crate) fn library() -> &'static [&'static str] {
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    ALL.get_or_init(|| {
        let all: HashMap<&'static str, serde::de::IgnoredAny> =
            serde_json::from_str(include_str!("glyphs.json")).unwrap_or_default();
        let mut all: Vec<_> = all
            .into_keys()
            .filter(|name| name.starts_with("lib:"))
            .collect();
        all.sort_unstable();
        all
    })
}

/// The drawing of a glyph, with `currentColor` where its colour goes.
pub(crate) fn glyph(name: &str) -> Option<&'static str> {
    if let Some(icon) = name.strip_prefix("pulso-") {
        return Some(match icon {
            "monitor" => include_str!("../../assets/pulso/monitor.svg"),
            "return" => include_str!("../../assets/pulso/return.svg"),
            "audio" => include_str!("../../assets/pulso/audio.svg"),
            "cortar" => include_str!("../../assets/pulso/cortar.svg"),
            "detener" => include_str!("../../assets/pulso/detener.svg"),
            "estudio" => include_str!("../../assets/pulso/estudio.svg"),
            "exportar" => include_str!("../../assets/pulso/exportar.svg"),
            "grabar" => include_str!("../../assets/pulso/grabar.svg"),
            "record" => include_str!("../../assets/pulso/record.svg"),
            "pausa" => include_str!("../../assets/pulso/pausa.svg"),
            "timeline" => include_str!("../../assets/pulso/timeline.svg"),
            "pulso" => include_str!("../../assets/pulso/pulso.svg"),
            "reanudar" => include_str!("../../assets/pulso/reanudar.svg"),
            "wordmark" => include_str!("../../assets/pulso/wordmark.svg"),
            _ => return None,
        });
    }
    static ALL: OnceLock<HashMap<String, String>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        serde_json::from_str(include_str!("glyphs.json"))
            .expect("the bar's glyphs are well written")
    });
    all.get(name).map(String::as_str)
}

impl Words {
    pub(crate) fn get(&self, key: &str) -> &str {
        if crate::pulse::AVAILABLE {
            match key {
                "w.pulso" => return "Pulse",
                "widget.pulsoDesc" => return self.get("pulse.info"),
                _ => {}
            }
        }
        debug_assert!(self.text.contains_key(key), "no text for {key}");
        self.text.get(key).map_or("", |text| text)
    }

    /// The text of a value that came from the settings: one that is not known
    /// (another version's, or written by hand) is told as the usual one.
    pub(crate) fn of(&self, sort: &str, value: &str, usual: &str) -> &str {
        let own = self.text.get(&*format!("{sort}.{value}"));
        own.map_or_else(|| self.get(&format!("{sort}.{usual}")), |text| text)
    }

    /// The name of a kind of widget. One that a newer Booki left in a profile
    /// has none here, and is told by its own.
    pub(crate) fn widget<'a>(&'a self, kind: &'a str) -> &'a str {
        if crate::pulse::AVAILABLE && kind == "pulso" {
            return "Pulse";
        }
        self.text
            .get(&*format!("w.{kind}"))
            .map_or(kind, |text| text)
    }

    /// A text with something in it: `{name}` is where it goes.
    pub(crate) fn with(&self, key: &str, name: &str, value: &str) -> String {
        self.get(key).replace(&format!("{{{name}}}"), value)
    }

    /// `cycle` is "12", "24" or what the language does.
    pub(crate) fn time(&self, now: &Now, cycle: &str, seconds: bool) -> String {
        let halves = match cycle {
            "12" => Some(self.dates.halves.as_ref().map_or(["AM", "PM"], |halves| {
                [halves[0].as_str(), halves[1].as_str()]
            })),
            "24" => None,
            _ => self
                .dates
                .halves
                .as_ref()
                .map(|halves| [halves[0].as_str(), halves[1].as_str()]),
        };
        let hour = match halves {
            Some(_) => (now.hour + 11) % 12 + 1,
            None => now.hour,
        };
        let mut said = format!("{hour:02}:{:02}", now.minute);
        if seconds {
            said += &format!(":{:02}", now.second);
        }
        if let Some(halves) = halves {
            said += &format!(" {}", halves[usize::from(now.hour >= 12)]);
        }
        said
    }

    fn dated(&self, pattern: &str, now: &Now, long: bool) -> String {
        let (weekdays, months) = if long {
            (&self.dates.long_weekdays, &self.dates.long_months)
        } else {
            (&self.dates.weekdays, &self.dates.months)
        };
        let of = |names: &[String], at: usize| names.get(at).cloned().unwrap_or_default();
        pattern
            .replace("{weekday}", &of(weekdays, usize::from(now.weekday)))
            .replace("{month}", &of(months, usize::from(now.month).max(1) - 1))
            .replace("{day}", &now.day.to_string())
    }

    /// "Wed, Dec 23"
    pub(crate) fn date(&self, now: &Now) -> String {
        self.dated(&self.dates.date, now, false)
    }
    /// "December 23"
    pub(crate) fn day_month(&self, now: &Now) -> String {
        self.dated(&self.dates.day_month, now, true)
    }
    /// "Dec Wed"
    pub(crate) fn month_weekday(&self, now: &Now) -> String {
        self.dated(&self.dates.month_weekday, now, false)
    }
    /// "Wednesday"
    /// What groups thousands, and what parts the rest.
    pub(crate) fn marks(&self) -> (char, char) {
        let one = |text: &str, or| text.chars().next().unwrap_or(or);
        (one(&self.dates.group, ','), one(&self.dates.decimal, '.'))
    }

    /// "2,4 MB".
    pub(crate) fn size(&self, bytes: u64) -> String {
        let units = &self.dates.units;
        let mut value = bytes as f64;
        let mut at = 0;
        while value >= 1000.0 && at + 1 < units.len() {
            value /= 1024.0;
            at += 1;
        }
        let number = if at > 0 && value < 10.0 {
            let number = format!("{value:.1}");
            number
                .trim_end_matches(".0")
                .replace('.', &self.dates.decimal)
        } else {
            format!("{value:.0}")
        };
        format!("{number} {}", units[at])
    }

    /// When something was changed: the time today, or else the day. Both are
    /// seconds, in the PC's own time.
    pub(crate) fn moment(&self, at: i64, now: i64) -> String {
        const DAY: i64 = 86_400;
        if at <= 0 {
            return String::new();
        }
        if at.div_euclid(DAY) == now.div_euclid(DAY) {
            let minute = at.rem_euclid(DAY) / 60;
            return format!("{}:{:02}", minute / 60, minute % 60);
        }
        let (year, month, day) = civil(at.div_euclid(DAY));
        let text = self
            .dates
            .day_short
            .replace("{day}", &day.to_string())
            .replace("{month}", &self.dates.months[month as usize - 1]);
        if year == civil(now.div_euclid(DAY)).0 {
            text
        } else {
            format!("{text} {year}")
        }
    }

    /// "5 min. ago", between two moments in milliseconds.
    pub(crate) fn ago(&self, now: i64, then: i64) -> String {
        let minutes = (now - then).max(0) / 60_000;
        let (unit, many) = match minutes {
            0 => return self.dates.now.clone(),
            1..60 => (0, minutes),
            60..1440 => (1, minutes / 60),
            _ => (2, minutes / 1440),
        };
        let [one, several] = &self.dates.ago[unit];
        let form = if many == 1 { one } else { several };
        form.replace("{n}", &many.to_string())
    }

    /// "18", or "6 PM" where they say it so.
    pub(crate) fn hour(&self, hour: u8) -> String {
        match &self.dates.halves {
            Some(halves) => format!(
                "{} {}",
                (hour + 11) % 12 + 1,
                halves[usize::from(hour >= 12)]
            ),
            None => format!("{hour}:00"),
        }
    }

    /// "24 dic", of a day counted from the first of 1970.
    pub(crate) fn day_of(&self, day: i64) -> String {
        let (_, month, day) = civil(day);
        self.dates
            .day_short
            .replace("{day}", &day.to_string())
            .replace("{month}", &self.dates.months[month as usize - 1])
    }

    /// 0 is Sunday.
    pub(crate) fn weekday_name(&self, day: u8) -> &str {
        &self.dates.weekdays[usize::from(day % 7)]
    }
    /// 1 to 12, as it begins a line.
    pub(crate) fn month_name(&self, month: usize) -> String {
        let name = &self.dates.month_names[(month + 11) % 12];
        let mut letters = name.chars();
        let first: String = letters
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        first + letters.as_str()
    }

    pub(crate) fn weekday(&self, now: &Now) -> String {
        let name = self.dated("{weekday}", now, true);
        let mut letters = name.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    }
    /// "Wed 4:16 PM", for when something starts again.
    pub(crate) fn weekday_time(&self, now: &Now) -> String {
        format!(
            "{} {}",
            self.dated("{weekday}", now, false),
            self.time(now, "", false)
        )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) const NOW: Now = Now {
        year: 2026,
        month: 12,
        day: 23,
        weekday: 3,
        hour: 16,
        minute: 5,
        second: 9,
        ms: 1_798_041_909_000,
    };

    #[test]
    fn dates_and_times_are_written_as_the_pages_write_them() {
        let said = |lang: &str| {
            let words = words(lang);
            (words.time(&NOW, "", false), words.date(&NOW))
        };
        assert_eq!(said("en"), ("04:05 PM".into(), "Wed, Dec 23".into()));
        assert_eq!(said("es"), ("16:05".into(), "mié, 23 dic".into()));
        assert_eq!(said("de"), ("16:05".into(), "Mi, 23. Dez.".into()));
        assert_eq!(words("es").time(&NOW, "12", true), "04:05:09 PM");
        assert_eq!(words("en").time(&NOW, "24", false), "16:05");
        assert_eq!(words("es").weekday(&NOW), "Miércoles");
        assert_eq!(words("es").day_month(&NOW), "23 de diciembre");
        assert_eq!(NOW.date(), "2026-12-23");
    }

    #[test]
    fn sizes_and_days_are_told_as_each_language_does() {
        assert_eq!(words("en").size(512), "512 B");
        assert_eq!(words("es").size(2_516_582), "2,4 MB");
        assert_eq!(words("en").size(2_000 * 1024), "2 MB");
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_811), (2026, 12, 24));
        let there = Now {
            year: 2026,
            month: 12,
            day: 24,
            hour: 1,
            minute: 30,
            second: 10,
            ms: (20_811 * 86_400 - 2 * 3600 + 5400 + 9) * 1000,
            ..NOW
        };
        assert_eq!(there.offset(), 2 * 3600);
        let day = 20_811 * 86_400;
        assert_eq!(
            words("es").moment(day + 9 * 3600 + 300, day + 50_000),
            "9:05"
        );
        assert_eq!(words("es").moment(day - 86_400 * 21, day), "3 dic");
        assert_eq!(words("en").moment(day - 86_400 * 365, day), "Dec 24 2025");
    }

    #[test]
    fn an_unknown_language_is_told_in_english() {
        assert_eq!(words("xx").get("w.media"), words("en").get("w.media"));
        assert!(glyph("trash").is_some_and(|svg| svg.contains("currentColor")));
        assert!(glyph("nothing").is_none());
    }

    #[test]
    fn a_widget_nobody_knows_is_told_by_its_kind() {
        assert_eq!(words("en").widget("clock"), words("en").get("w.clock"));
        assert_eq!(words("es").widget("of-tomorrow"), "of-tomorrow");
    }
}
