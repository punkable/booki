//! The PC's own clock, for what follows the person's day.
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moment {
    /// 0 = Sunday … 6 = Saturday.
    pub day: u8,
    /// Minutes since midnight.
    pub minute: u32,
    /// "2026-12-23", so dates compare as text.
    pub date: String,
}

impl Moment {
    /// Days since 1970 of the local date.
    pub(crate) fn day_number(&self) -> u32 {
        let mut parts = self
            .date
            .split('-')
            .filter_map(|part| part.parse::<i64>().ok());
        let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next())
        else {
            return 0;
        };
        // Howard Hinnant's algorithm, the other way round.
        let year = if month <= 2 { year - 1 } else { year };
        let era = year / 400;
        let yoe = year - era * 400;
        let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        (era * 146_097 + doe - 719_468) as u32
    }
}

#[cfg(windows)]
pub(crate) fn local_now() -> Moment {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Moment {
        day: now.wDayOfWeek as u8,
        minute: u32::from(now.wHour) * 60 + u32::from(now.wMinute),
        date: format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay),
    }
}

/// Only for running the interface elsewhere while developing: UTC.
#[cfg(not(windows))]
pub(crate) fn local_now() -> Moment {
    let minutes = now_ms() / 60_000;
    let days = minutes / 1440;
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Moment {
        day: ((days + 4) % 7) as u8,
        minute: (minutes % 1440) as u32,
        date: format!("{year:04}-{month:02}-{:02}", doy - (153 * mp + 2) / 5 + 1),
    }
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `2026-12-25T10:00:00+01:00` as Unix seconds.
pub(crate) fn rfc3339_seconds(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') {
        return None;
    }
    let num = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let rest = text[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match rest {
        "" | "Z" | "z" => 0,
        _ => {
            let sign = if rest.starts_with('-') { -1 } else { 1 };
            let oh = rest.get(1..3)?.parse::<i64>().ok()?;
            let om = rest.get(4..6)?.parse::<i64>().ok()?;
            sign * (oh * 3600 + om * 60)
        }
    };
    // Days from civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss - offset)
}

/// "09:30" as minutes since midnight.
pub(crate) fn minutes_of(text: &str) -> Option<u32> {
    let (hours, minutes) = text.split_once(':')?;
    let (hours, minutes): (u32, u32) = (hours.trim().parse().ok()?, minutes.trim().parse().ok()?);
    (hours < 24 && minutes < 60).then(|| hours * 60 + minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_a_number_of_days() {
        let on = |date: &str| {
            Moment {
                day: 0,
                minute: 0,
                date: date.into(),
            }
            .day_number()
        };
        assert_eq!(on("1970-01-01"), 0);
        assert_eq!(on("2024-03-01") - on("2024-02-28"), 2);
        assert_eq!(on("2026-12-23"), 20_810);
        assert_eq!(on(&local_now().date), (now_ms() / 86_400_000) as u32);
    }

    #[test]
    fn times_are_read_and_nonsense_is_not() {
        assert_eq!(minutes_of("09:30"), Some(570));
        assert_eq!(minutes_of("24:00"), None);
        assert_eq!(minutes_of("noon"), None);
    }

    #[test]
    fn a_date_with_its_hour_from_utc_is_read() {
        assert_eq!(rfc3339_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(rfc3339_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(rfc3339_seconds("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(rfc3339_seconds("yesterday"), None);
    }

    #[test]
    fn no_time_can_end_the_dock() {
        crate::util::batter::texts(&["2026-12-27T10:00:00.5+02:00", "22:30"], |text| {
            let _ = (rfc3339_seconds(text), minutes_of(text));
        });
    }
}
