//! Automatic profiles: switch by connected monitors and by schedule. Applied
//! only when the answer changes, so a profile picked by hand stays until the
//! next change of schedule or monitors.
use crate::config::{self, ProfileRules};
use crate::profiles;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const LOOK: Duration = Duration::from_secs(30);

/// Minutes after midnight for "HH:MM".
fn clock(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A local moment: day of the week (0 = Sunday) and minutes after midnight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    day: u8,
    minute: u32,
}

/// A range that ends before it starts (22:00 to 06:00) runs overnight, and
/// counts for the day it started.
fn in_schedule(rules: &ProfileRules, now: Moment) -> bool {
    let or = |text: &str, default: &str| clock(if text.is_empty() { default } else { text });
    let (Some(from), Some(to)) = (
        or(&rules.schedule_from, "09:00"),
        or(&rules.schedule_to, "18:00"),
    ) else {
        return false;
    };
    let on = |day: u8| rules.schedule_days.contains(&day);
    if from < to {
        on(now.day) && (from..to).contains(&now.minute)
    } else if from == to {
        false
    } else if now.minute >= from {
        on(now.day)
    } else {
        now.minute < to && on((now.day + 6) % 7)
    }
}

/// The profile the rules want: an external monitor first, then the schedule,
/// then the fallback. Empty when they ask for nothing; a deleted one is nothing.
fn wanted(rules: &ProfileRules, now: Moment, monitors: usize, known: &[String]) -> String {
    let real = |name: &str| !name.is_empty() && known.iter().any(|k| k == name);
    if !rules.enabled {
        return String::new();
    }
    if monitors >= 2 && real(&rules.monitor_profile) {
        return rules.monitor_profile.clone();
    }
    if real(&rules.schedule_profile) && in_schedule(rules, now) {
        return rules.schedule_profile.clone();
    }
    if real(&rules.other_profile) {
        return rules.other_profile.clone();
    }
    String::new()
}

#[cfg(windows)]
fn local_now() -> Moment {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Moment {
        day: now.wDayOfWeek as u8,
        minute: u32::from(now.wHour) * 60 + u32::from(now.wMinute),
    }
}

/// Only for running the interface elsewhere while developing: UTC.
#[cfg(not(windows))]
fn local_now() -> Moment {
    let minutes = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 60)
        .unwrap_or(0);
    Moment {
        day: ((minutes / 1440 + 4) % 7) as u8,
        minute: (minutes % 1440) as u32,
    }
}

pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let changes = config::changes();
    std::thread::spawn(move || {
        let mut last: Option<String> = None;
        loop {
            let live = config::snapshot();
            let waited = if live.profile_rules.enabled {
                let monitors = app
                    .get_webview_window("dock")
                    .and_then(|dock| dock.available_monitors().ok())
                    .map_or(1, |list| list.len());
                let want = wanted(
                    &live.profile_rules,
                    local_now(),
                    monitors,
                    &profiles::names(),
                );
                if last.as_ref() != Some(&want) {
                    last = Some(want.clone());
                    if !want.is_empty() && want != live.last_profile {
                        if let Err(error) = profiles::switch_to(&app, &want, None) {
                            log::warn!("Automatic profile {want}: {error}");
                            last = None; // try again on the next look
                        }
                    }
                }
                changes.recv_timeout(LOOK)
            } else {
                last = None;
                changes.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            if waited == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            while changes.try_recv().is_ok() {}
            // Changed rules are answered afresh, even with the same profile.
            if config::snapshot().profile_rules != live.profile_rules {
                last = None;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> ProfileRules {
        ProfileRules {
            enabled: true,
            monitor_profile: "Desk".into(),
            schedule_profile: "Work".into(),
            schedule_from: "09:00".into(),
            schedule_to: "18:00".into(),
            schedule_days: vec![1, 2, 3, 4, 5],
            other_profile: "Home".into(),
        }
    }
    fn at(day: u8, h: u32, m: u32) -> Moment {
        Moment {
            day,
            minute: h * 60 + m,
        }
    }
    fn ask(rules: &ProfileRules, now: Moment, monitors: usize) -> String {
        let known = ["Desk", "Work", "Home"].map(String::from);
        wanted(rules, now, monitors, &known)
    }

    #[test]
    fn monitors_then_schedule_then_the_rest_of_the_time() {
        let r = rules();
        assert_eq!(ask(&r, at(1, 10, 0), 1), "Work");
        assert_eq!(ask(&r, at(1, 18, 0), 1), "Home");
        assert_eq!(ask(&r, at(6, 10, 0), 1), "Home");
        assert_eq!(ask(&r, at(1, 10, 0), 2), "Desk");
    }

    #[test]
    fn overnight_counts_for_the_day_it_started() {
        let r = ProfileRules {
            schedule_from: "22:00".into(),
            schedule_to: "06:00".into(),
            schedule_days: vec![5],
            ..rules()
        };
        assert!(in_schedule(&r, at(5, 23, 0)));
        assert!(in_schedule(&r, at(6, 2, 0)));
        assert!(!in_schedule(&r, at(6, 23, 0)));
        assert!(!in_schedule(&r, at(5, 2, 0)));
    }

    #[test]
    fn nothing_is_asked_when_off_or_for_a_deleted_profile() {
        let off = ProfileRules {
            enabled: false,
            ..rules()
        };
        assert_eq!(ask(&off, at(1, 10, 0), 1), "");
        let gone = ProfileRules {
            other_profile: "Gone".into(),
            ..rules()
        };
        assert_eq!(ask(&gone, at(6, 10, 0), 1), "");
        assert_eq!(clock("09:30"), Some(570));
        assert_eq!(clock("24:00"), None);
        assert_eq!(clock("nine"), None);
    }
}
