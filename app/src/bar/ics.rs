//! What a calendar that is shared by a link says (iCalendar, RFC 5545): what
//! there is on the days that are asked for, by the clock of this PC.
use super::words::days_of;
use std::collections::{HashMap, HashSet};

/// Something of a calendar, on one day.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Event {
    /// Days since 1970, here.
    pub day: i64,
    /// The minutes of the day it begins and ends at; None: all of it.
    pub at: Option<(i64, i64)>,
    pub text: String,
    pub place: String,
}

/// A time as it is written: minutes since 1970 of some clock.
type Minutes = i64;
const DAY: i64 = 1440;

/// Whose clock a time is of.
#[derive(Clone, Debug, PartialEq, Default)]
enum Clock {
    World,
    /// Whatever the clock of who reads it says.
    #[default]
    Here,
    Of(String),
}
#[derive(Clone, Debug, PartialEq, Default)]
struct Time {
    minutes: Minutes,
    /// A day, with no hour.
    whole: bool,
    clock: Clock,
}

#[derive(Default, Debug)]
struct Rule {
    every: String,
    interval: i64,
    until: Option<Time>,
    count: Option<i64>,
    /// Which one of the month (0: all of them), and the day of the week from
    /// Monday (0).
    days: Vec<(i64, i64)>,
    month_days: Vec<i64>,
    months: Vec<i64>,
}

#[derive(Default, Debug)]
struct Entry {
    uid: String,
    text: String,
    place: String,
    start: Option<Time>,
    end: Option<Time>,
    /// Its length, when it is told in place of the end.
    long: Option<i64>,
    rule: Option<Rule>,
    not: Vec<Time>,
    also: Vec<Time>,
    /// The one of several it takes the place of.
    instead: Option<Time>,
    gone: bool,
}

/// A change of the hour in a zone: from when, by what, and what for.
#[derive(Debug, Default)]
struct Shift {
    from: Minutes,
    offset: i64,
    rule: Option<Rule>,
}

/// The lines as they were before they were cut for being long.
fn whole_lines(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        match (line.strip_prefix([' ', '\t']), all.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => all.push(line.into()),
        }
    }
    all
}

/// "DTSTART;TZID=Europe/Madrid:2026…" → its name, what goes with it, its value.
fn parts(line: &str) -> Option<(String, HashMap<String, String>, &str)> {
    let mut quoted = false;
    let cut = line.char_indices().find(|(_, c)| {
        if *c == '"' {
            quoted = !quoted;
        }
        *c == ':' && !quoted
    })?;
    let (head, value) = (&line[..cut.0], &line[cut.0 + 1..]);
    let mut head = head.split(';');
    let name = head.next()?.to_ascii_uppercase();
    let with = head
        .filter_map(|one| one.split_once('='))
        .map(|(key, value)| {
            (
                key.to_ascii_uppercase(),
                value.trim_matches('"').to_string(),
            )
        })
        .collect();
    Some((name, with, value))
}

fn plain(value: &str) -> String {
    let mut out = String::new();
    let mut all = value.chars();
    while let Some(c) = all.next() {
        match c {
            '\\' => match all.next() {
                Some('n' | 'N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    words.join(" ").chars().take(160).collect()
}

fn number(text: &str, range: std::ops::Range<usize>) -> Option<i64> {
    text.get(range)?.parse().ok()
}
fn time(value: &str, zone: Option<&String>) -> Option<Time> {
    let day = days_of(
        number(value, 0..4)?,
        number(value, 4..6)?,
        number(value, 6..8)?,
    );
    if !value.contains('T') {
        return Some(Time {
            minutes: day * DAY,
            whole: true,
            clock: Clock::Here,
        });
    }
    let at = number(value, 9..11)? * 60 + number(value, 11..13)?;
    let clock = match zone {
        _ if value.ends_with('Z') => Clock::World,
        Some(zone) => Clock::Of(zone.clone()),
        None => Clock::Here,
    };
    Some(Time {
        minutes: day * DAY + at,
        whole: false,
        clock,
    })
}

/// "PT1H30M", "P1D" → minutes.
fn length(value: &str) -> Option<i64> {
    let (mut all, mut some) = (0_i64, String::new());
    for c in value.trim_start_matches('+').chars() {
        let each = match c {
            '0'..='9' => {
                some.push(c);
                continue;
            }
            'W' => 7 * DAY,
            'D' => DAY,
            'H' => 60,
            'M' => 1,
            'S' => 0,
            'P' | 'T' => continue,
            _ => return None,
        };
        all = some
            .parse::<i64>()
            .ok()?
            .saturating_mul(each)
            .saturating_add(all);
        some.clear();
    }
    Some(all)
}

fn weekday(two: &str) -> Option<i64> {
    let all = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    all.iter().position(|day| *day == two).map(|at| at as i64)
}
fn rule(value: &str) -> Rule {
    let mut rule = Rule {
        interval: 1,
        ..Default::default()
    };
    for (key, value) in value.split(';').filter_map(|one| one.split_once('=')) {
        let numbers = || {
            value
                .split(',')
                .filter_map(|one| one.parse().ok())
                .collect()
        };
        match key.to_ascii_uppercase().as_str() {
            "FREQ" => rule.every = value.to_ascii_uppercase(),
            "INTERVAL" => rule.interval = value.parse().unwrap_or(1).max(1),
            "COUNT" => rule.count = value.parse().ok(),
            "UNTIL" => rule.until = time(value, None),
            "BYMONTHDAY" => rule.month_days = numbers(),
            "BYMONTH" => rule.months = numbers(),
            "BYDAY" => {
                rule.days = value
                    .split(',')
                    .filter_map(|one| {
                        let cut = one.len().checked_sub(2)?;
                        let which = one.get(..cut)?;
                        let nth = if which.is_empty() {
                            0
                        } else {
                            which.parse().ok()?
                        };
                        Some((nth, weekday(one.get(cut..)?)?))
                    })
                    .collect();
            }
            _ => {}
        }
    }
    rule
}

/// The day of the week from Monday (0): 1970 began on a Thursday.
fn of_week(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}
fn civil(day: i64) -> (i64, i64, i64) {
    let (year, month, date) = super::words::civil(day);
    (year, i64::from(month), i64::from(date))
}
fn month_long(year: i64, month: i64) -> i64 {
    let (next_year, next) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    days_of(next_year, next, 1) - days_of(year, month, 1)
}

impl Rule {
    /// Whether one falls on that day, of what began on `start`.
    fn falls(&self, start: i64, day: i64) -> bool {
        if day < start {
            return false;
        }
        let ((y0, m0, d0), (y, m, d)) = (civil(start), civil(day));
        if !self.months.is_empty() && !self.months.contains(&m) {
            return false;
        }
        let week = of_week(day);
        // Which of its kind it is in the month, from its beginning and its end.
        let long = month_long(y, m);
        let nth = |(which, own): &(i64, i64)| {
            *own == week
                && (*which == 0 || *which == (d - 1) / 7 + 1 || *which == -((long - d) / 7 + 1))
        };
        let of_month = |usual: bool| {
            let dates = &self.month_days;
            let dated = dates.contains(&d) || dates.contains(&(d - long - 1));
            match (dates.is_empty(), self.days.is_empty()) {
                (true, true) => usual,
                (false, true) => dated,
                (true, false) => self.days.iter().any(nth),
                (false, false) => dated && self.days.iter().any(nth),
            }
        };
        match self.every.as_str() {
            "DAILY" => {
                (day - start) % self.interval == 0
                    && (self.days.is_empty() || self.days.iter().any(|(_, own)| *own == week))
            }
            "WEEKLY" => {
                let monday = |day: i64| day - of_week(day);
                (monday(day) - monday(start)) / 7 % self.interval == 0
                    && match self.days.is_empty() {
                        true => week == of_week(start),
                        false => self.days.iter().any(|(_, own)| *own == week),
                    }
            }
            "MONTHLY" => ((y - y0) * 12 + m - m0) % self.interval == 0 && of_month(d == d0),
            "YEARLY" => {
                (y - y0) % self.interval == 0
                    && (m == m0 || !self.months.is_empty())
                    && of_month(d == d0)
            }
            _ => day == start,
        }
    }
}

impl Entry {
    /// The days it falls on, of the ones that are asked for, by its own clock.
    fn days(&self, start: &Time, [from, to]: [i64; 2]) -> Vec<i64> {
        let first = start.minutes.div_euclid(DAY);
        let Some(rule) = &self.rule else {
            return if (from..=to).contains(&first) {
                vec![first]
            } else {
                Vec::new()
            };
        };
        let ends = rule
            .until
            .as_ref()
            .map(|until| until.minutes.div_euclid(DAY));
        let last = ends.map_or(to, |ends| ends.min(to));
        // Those that are counted have to be counted from the beginning; nobody
        // counts for more than some years.
        const MOST: i64 = 366 * 12;
        let begins = match rule.count {
            Some(_) if to - first < MOST => first,
            Some(_) => return Vec::new(),
            None => first.max(from),
        };
        let mut left = rule.count.unwrap_or(i64::MAX);
        let mut all = Vec::new();
        for day in begins..=last {
            // The first one is always there, whatever the rule says.
            if day == first || rule.falls(first, day) {
                left -= 1;
                if day >= from {
                    all.push(day);
                }
                if left <= 0 {
                    break;
                }
            }
        }
        all
    }
}

/// What its zones say: how far each is from the world at some moment.
struct Zones(HashMap<String, Vec<Shift>>);
impl Zones {
    /// From a time of that clock to minutes of the world. None: it is of here.
    fn world(&self, clock: &Clock, minutes: Minutes) -> Option<Minutes> {
        let zone = match clock {
            Clock::World => return Some(minutes),
            Clock::Here => return None,
            Clock::Of(zone) => self.0.get(zone)?,
        };
        // The last change there was before it.
        let day = minutes.div_euclid(DAY);
        let last = zone.iter().filter_map(|shift| {
            let first = shift.from.div_euclid(DAY);
            let at = shift.from.rem_euclid(DAY);
            let found = match &shift.rule {
                None => first,
                Some(rule) => {
                    let ends = rule
                        .until
                        .as_ref()
                        .map(|until| until.minutes.div_euclid(DAY));
                    let from = ends.map_or(day, |ends| ends.min(day));
                    (0..=370)
                        .map(|back| from - back)
                        .take_while(|day| *day >= first)
                        .find(|own| rule.falls(first, *own) && own * DAY + at <= minutes)
                        .unwrap_or(first)
                }
            };
            let when = found * DAY + at;
            (when <= minutes).then_some((when, shift.offset))
        });
        let offset = last.max_by_key(|(when, _)| *when).map(|(_, offset)| offset);
        let usual = || {
            zone.iter()
                .min_by_key(|shift| shift.from)
                .map(|shift| shift.offset)
        };
        Some(minutes - offset.or_else(usual)?)
    }
}

/// "+0130" → minutes.
fn offset(value: &str) -> Option<i64> {
    let sign = if value.starts_with('-') { -1 } else { 1 };
    let digits = value.trim_start_matches(['+', '-']);
    Some(sign * (number(digits, 0..2)? * 60 + number(digits, 2..4)?))
}

/// A calendar: how it is called, and what it has.
pub(crate) struct Calendar {
    pub name: String,
    entries: Vec<Entry>,
    zones: Zones,
}

pub(crate) fn read(text: &str) -> Option<Calendar> {
    if !text
        .trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with("BEGIN:VCALENDAR")
    {
        return None;
    }
    let mut name = String::new();
    let mut entries = Vec::new();
    let mut zones: HashMap<String, Vec<Shift>> = HashMap::new();
    // What is open: an alarm inside an event has a text of its own.
    let mut open: Vec<String> = Vec::new();
    let (mut entry, mut zone, mut shift) = (Entry::default(), String::new(), Shift::default());
    for line in whole_lines(text) {
        let Some((key, with, value)) = parts(&line) else {
            continue;
        };
        let zoned = with.get("TZID");
        let times = || value.split(',').filter_map(|one| time(one, zoned));
        match (key.as_str(), open.last().map(String::as_str)) {
            ("BEGIN", _) => {
                match value {
                    "VEVENT" => entry = Entry::default(),
                    "VTIMEZONE" => zone.clear(),
                    "STANDARD" | "DAYLIGHT" => shift = Shift::default(),
                    _ => {}
                }
                open.push(value.into());
            }
            ("END", _) => {
                match value {
                    "VEVENT" => entries.push(std::mem::take(&mut entry)),
                    "STANDARD" | "DAYLIGHT" => zones
                        .entry(zone.clone())
                        .or_default()
                        .push(std::mem::take(&mut shift)),
                    _ => {}
                }
                open.pop();
            }
            ("X-WR-CALNAME", Some("VCALENDAR")) => name = plain(value),
            ("TZID", Some("VTIMEZONE")) => zone = value.into(),
            (key, Some("STANDARD" | "DAYLIGHT")) => match key {
                "DTSTART" => shift.from = time(value, None).map_or(0, |time| time.minutes),
                "TZOFFSETTO" => shift.offset = offset(value).unwrap_or(0),
                "RRULE" => shift.rule = Some(rule(value)),
                _ => {}
            },
            (key, Some("VEVENT")) => match key {
                "UID" => entry.uid = value.into(),
                "SUMMARY" => entry.text = plain(value),
                "LOCATION" => entry.place = plain(value),
                "DTSTART" => entry.start = time(value, zoned),
                "DTEND" => entry.end = time(value, zoned),
                "DURATION" => entry.long = length(value),
                "RRULE" => entry.rule = Some(rule(value)),
                "EXDATE" => entry.not.extend(times()),
                "RDATE" => entry.also.extend(times()),
                "RECURRENCE-ID" => entry.instead = time(value, zoned),
                "STATUS" => entry.gone = value.eq_ignore_ascii_case("CANCELLED"),
                _ => {}
            },
            _ => {}
        }
    }
    Some(Calendar {
        name,
        entries,
        zones: Zones(zones),
    })
}

impl Calendar {
    /// What there is from one day to another. `here` puts minutes of the world
    /// on the clock of this PC.
    pub(crate) fn between(
        &self,
        [from, to]: [i64; 2],
        here: impl Fn(Minutes) -> Minutes,
    ) -> Vec<Event> {
        let place = |time: &Time| match self.zones.world(&time.clock, time.minutes) {
            Some(world) if !time.whole => here(world),
            _ => time.minutes,
        };
        // Those that were changed are told by themselves.
        let changed: HashSet<(&str, Minutes)> = self
            .entries
            .iter()
            .filter_map(|one| Some((one.uid.as_str(), place(one.instead.as_ref()?))))
            .collect();
        let mut all = Vec::new();
        for one in self.entries.iter().filter(|one| !one.gone) {
            let Some(start) = &one.start else { continue };
            let long = match (&one.end, one.long) {
                (Some(end), _) if end.clock == start.clock => end.minutes - start.minutes,
                (Some(end), _) => place(end) - place(start),
                (None, Some(long)) => long,
                (None, None) => i64::from(start.whole) * DAY,
            }
            .clamp(0, 60 * DAY);
            let at = start.minutes.rem_euclid(DAY);
            // One of several days began before, and another clock is of
            // another day.
            let wide = [from - 1 - long / DAY, to + 1];
            let mut starts: Vec<Time> = one
                .days(start, wide)
                .into_iter()
                .map(|day| Time {
                    minutes: day * DAY + at,
                    ..start.clone()
                })
                .collect();
            starts.extend(one.also.iter().cloned());
            let not: HashSet<Minutes> = one.not.iter().map(&place).collect();
            let days_off: HashSet<i64> = one
                .not
                .iter()
                .filter(|time| time.whole)
                .map(|time| time.minutes.div_euclid(DAY))
                .collect();
            for time in starts {
                let begins = place(&time);
                let day = begins.div_euclid(DAY);
                let moved = one.instead.is_none() && changed.contains(&(one.uid.as_str(), begins));
                if not.contains(&begins) || days_off.contains(&day) || moved {
                    continue;
                }
                let event = |day: i64, at: Option<(i64, i64)>| Event {
                    day,
                    at,
                    text: one.text.clone(),
                    place: one.place.clone(),
                };
                if start.whole {
                    let days = (long / DAY).max(1);
                    all.extend((day..day + days).map(|day| event(day, None)));
                } else {
                    let at = begins.rem_euclid(DAY);
                    all.push(event(day, Some((at, at + long))));
                }
            }
        }
        all.retain(|one| (from..=to).contains(&one.day) && !one.text.is_empty());
        all.sort_by(|a, b| (a.day, a.at, &a.text).cmp(&(b.day, b.at, &b.text)));
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MADRID: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Madrid\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nDTSTART:19700329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nDTSTART:19701025T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

    fn calendar(events: &str) -> Calendar {
        let text =
            format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Clases\r\n{MADRID}{events}END:VCALENDAR\r\n");
        read(&text).unwrap()
    }
    fn event(lines: &str) -> String {
        format!("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:X\r\n{lines}END:VEVENT\r\n")
    }
    /// The days and hours of what there is, on a PC in Madrid.
    fn told(events: &str, from: [i64; 3], days: i64) -> Vec<String> {
        let calendar = calendar(events);
        let first = days_of(from[0], from[1], from[2]);
        // Of the world to Madrid: two hours in summer.
        let here = |world: Minutes| {
            let (y, _, _) = civil(world.div_euclid(DAY));
            let last = |month: i64| {
                let end = days_of(y, month, 31);
                (end - (of_week(end) + 1) % 7) * DAY + 60
            };
            let summer = (last(3)..last(10)).contains(&world);
            world + if summer { 120 } else { 60 }
        };
        let all = calendar.between([first, first + days - 1], here);
        all.iter()
            .map(|one| {
                let (_, m, d) = civil(one.day);
                match one.at {
                    Some((at, _)) => format!("{m}-{d} {}:{:02}", at / 60, at % 60),
                    None => format!("{m}-{d}"),
                }
            })
            .collect()
    }

    #[test]
    fn hours_are_of_this_clock_whoever_wrote_them() {
        let zoned = event("DTSTART;TZID=Europe/Madrid:20261228T093000\r\nDURATION:PT1H\r\n");
        assert_eq!(told(&zoned, [2026, 12, 28], 1), ["12-28 9:30"]);
        let world = event("DTSTART:20261228T083000Z\r\n");
        assert_eq!(told(&world, [2026, 12, 28], 1), ["12-28 9:30"]);
        let summer = event("DTSTART:20260701T083000Z\r\n");
        assert_eq!(told(&summer, [2026, 7, 1], 1), ["7-1 10:30"]);
        let zoned = event("DTSTART;TZID=Europe/Madrid:20260701T093000\r\n");
        assert_eq!(told(&zoned, [2026, 7, 1], 1), ["7-1 9:30"]);
        // It is late there, and here it is another day.
        let late = event("DTSTART:20261228T233000Z\r\n");
        assert_eq!(told(&late, [2026, 12, 29], 1), ["12-29 0:30"]);
    }

    #[test]
    fn what_repeats_falls_where_it_says() {
        let of = |rule: &str, from: [i64; 3], days: i64| {
            let lines = format!("DTSTART;TZID=Europe/Madrid:20260105T100000\r\nRRULE:{rule}\r\n");
            told(&event(&lines), from, days)
        };
        assert_eq!(
            of("FREQ=WEEKLY;BYDAY=MO,WE", [2026, 12, 28], 7),
            ["12-28 10:00", "12-30 10:00"]
        );
        // Every two weeks from the 5th of January.
        assert_eq!(
            of("FREQ=WEEKLY;INTERVAL=2", [2026, 1, 5], 28),
            ["1-5 10:00", "1-19 10:00"]
        );
        assert_eq!(of("FREQ=DAILY;COUNT=3", [2026, 1, 5], 10).len(), 3);
        assert_eq!(
            of("FREQ=DAILY;UNTIL=20260107T235959Z", [2026, 1, 5], 10).len(),
            3
        );
        // The last Friday of each month, and the second Tuesday.
        assert_eq!(
            of("FREQ=MONTHLY;BYDAY=-1FR", [2026, 12, 1], 31),
            ["12-25 10:00"]
        );
        assert_eq!(
            of("FREQ=MONTHLY;BYDAY=2TU", [2026, 12, 1], 31),
            ["12-8 10:00"]
        );
        assert_eq!(
            of("FREQ=MONTHLY;BYMONTHDAY=-1", [2026, 2, 1], 28),
            ["2-28 10:00"]
        );
        assert_eq!(of("FREQ=YEARLY", [2027, 1, 1], 31), ["1-5 10:00"]);
        // The hour is the one of the wall, also in summer.
        assert_eq!(of("FREQ=WEEKLY", [2026, 7, 6], 1), ["7-6 10:00"]);
    }

    #[test]
    fn one_that_was_moved_or_taken_off_is_not_where_it_was() {
        let all = event("DTSTART;TZID=Europe/Madrid:20261221T100000\r\nRRULE:FREQ=DAILY\r\nEXDATE;TZID=Europe/Madrid:20261222T100000\r\n")
            + &event("DTSTART;TZID=Europe/Madrid:20261223T170000\r\nRECURRENCE-ID;TZID=Europe/Madrid:20261223T100000\r\n")
            + &event("DTSTART:20261224T080000Z\r\nSTATUS:CANCELLED\r\n");
        assert_eq!(
            told(&all, [2026, 12, 21], 4),
            ["12-21 10:00", "12-23 17:00", "12-24 10:00"]
        );
    }

    #[test]
    fn whole_days_and_long_lines() {
        let days = event("DTSTART;VALUE=DATE:20261230\r\nDTEND;VALUE=DATE:20270102\r\n");
        assert_eq!(told(&days, [2026, 12, 29], 4), ["12-30", "12-31", "1-1"]);
        // Asked for in the middle of it.
        assert_eq!(told(&days, [2026, 12, 31], 1), ["12-31"]);
        let text = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:b\nDTSTART:20261228T090000\nSUMMARY:Reuni\n ón\\, sala \\\"B\\\"\nLOCATION:Aula 3\nBEGIN:VALARM\nSUMMARY:No\nEND:VALARM\nEND:VEVENT\nEND:VCALENDAR";
        let calendar = read(text).unwrap();
        let day = days_of(2026, 12, 28);
        let all = calendar.between([day, day], |world| world);
        assert_eq!(
            (all[0].text.as_str(), all[0].place.as_str()),
            ("Reunión, sala \"B\"", "Aula 3")
        );
        assert!(read("<html>").is_none());
    }

    #[test]
    fn strange_ones_do_not_break_it() {
        for lines in [
            "DTSTART:2026\r\n",
            "DTSTART:20269999T999999Z\r\nRRULE:FREQ=MONTHLY;BYDAY=9XX,,;INTERVAL=0\r\n",
            "DTSTART:20261228T090000\r\nRRULE:FREQ=;COUNT=-4\r\n",
            "DTSTART;TZID=Nowhere:20261228T090000\r\nDURATION:PXX\r\n",
            "RRULE:FREQ=DAILY\r\n",
            "DTSTART:19000101T000000Z\r\nRRULE:FREQ=DAILY;COUNT=999999999\r\n",
            "DTSTART:20261228T090000\r\nDURATION:P999999999999999999W\r\n",
            "DTSTART:99991231T235959Z\r\nDTEND:00000101T000000\r\nRRULE:FREQ=YEARLY;INTERVAL=9223372036854775807\r\n",
            "DTSTART;TZID=Europe/Madrid:20261228T09é000\r\nEXDATE:,,;\r\nBYDAY=é\r\nRRULE:FREQ=WEEKLY;BYDAY=é,ñMO\r\n",
            "DTSTART:20261228T090000\r\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-9223372036854775808;BYDAY=-9223372036854775808MO\r\n",
        ] {
            told(&event(lines), [2026, 12, 28], 3);
        }
        // Cut anywhere, it is read as far as it goes.
        let whole = format!(
            "BEGIN:VCALENDAR\r\n{MADRID}{}",
            event("DTSTART;TZID=Europe/Madrid:20261228T090000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO\r\n")
        );
        let day = days_of(2026, 12, 28);
        for cut in 16..whole.len() {
            if let Some(one) = whole.get(..cut).and_then(read) {
                one.between([day, day + 1], |world| world);
            }
        }
    }

    #[test]
    fn no_calendar_can_end_the_dock() {
        let all = [
            event("DTSTART;TZID=Europe/Madrid:20261228T093000\r\nDURATION:PT1H\r\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,-1WE;COUNT=9\r\nEXDATE:20270101T093000Z\r\n"),
            event("DTSTART;VALUE=DATE:20261228\r\nDTEND;VALUE=DATE:20261230\r\nRRULE:FREQ=YEARLY;UNTIL=20400101\r\n"),
        ];
        let all = all.map(|one| format!("BEGIN:VCALENDAR\r\n{MADRID}{one}END:VCALENDAR\r\n"));
        crate::util::batter::texts(&[&all[0], &all[1]], |text| {
            if let Some(calendar) = read(text) {
                calendar.between([20_800, 20_860], |world| world.saturating_add(60));
            }
        });
    }
}
