//! What the bar says and the glyphs it draws, copied from the pages' own
//! sources (scripts/bar-assets.mjs) so there is one of each.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dates {
    weekdays: Vec<String>,
    long_weekdays: Vec<String>,
    months: Vec<String>,
    long_months: Vec<String>,
    date: String,
    day_month: String,
    month_weekday: String,
    /// "AM" and "PM", where the day is told in halves.
    halves: Option<[String; 2]>,
}

#[derive(Deserialize)]
pub(crate) struct Words {
    text: HashMap<String, String>,
    dates: Dates,
}

/// A moment of the person's day, as the PC's clock has it.
#[derive(Clone, Copy, PartialEq, Debug)]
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
    /// "2026-12-23", as tasks are ticked off.
    pub(crate) fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

pub(crate) fn words(language: &str) -> &'static Words {
    static ALL: OnceLock<HashMap<String, Words>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        serde_json::from_str(include_str!("words.json")).expect("the bar's words are well written")
    });
    all.get(language).unwrap_or_else(|| &all["en"])
}

/// The drawing of a glyph, with `currentColor` where its colour goes.
pub(crate) fn glyph(name: &str) -> Option<&'static str> {
    static ALL: OnceLock<HashMap<String, String>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        serde_json::from_str(include_str!("glyphs.json"))
            .expect("the bar's glyphs are well written")
    });
    all.get(name).map(String::as_str)
}

impl Words {
    pub(crate) fn get(&self, key: &str) -> &str {
        debug_assert!(self.text.contains_key(key), "no text for {key}");
        self.text.get(key).map_or("", String::as_str)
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
    fn an_unknown_language_is_told_in_english() {
        assert_eq!(words("xx").get("w.media"), words("en").get("w.media"));
        assert!(glyph("trash").is_some_and(|svg| svg.contains("currentColor")));
        assert!(glyph("nothing").is_none());
    }
}
