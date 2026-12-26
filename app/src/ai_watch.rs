//! What OpenCode uses and what is left of its plan, followed while its widget
//! is on the dock, in sight or not. The reading is told when it changes, and
//! once when a plan someone had nearly used up starts over.
use crate::bar::{self, News};
use crate::opencode::{self, Usage, UsageWindow};
use crate::{config, util, win};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(300);
/// A film or a game is in front: it can wait, and is looked at this often.
const IN_THE_WAY: Duration = Duration::from_secs(20);
/// Two asked within this time get the same answer.
const RECENT: Duration = Duration::from_secs(60);
/// Below this nobody was waiting for the plan to start over.
const NEARLY: f32 = 80.0;
/// What was known this long ago says nothing of today.
const REMEMBER: i64 = 8 * 86_400;

static LAST: Mutex<Option<(Instant, Usage)>> = Mutex::new(None);

/// Reading it takes a moment: whoever asks meanwhile waits for the same.
fn reading(recent: Duration) -> Usage {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, now)) = &*last {
        if at.elapsed() < recent {
            return now.clone();
        }
    }
    let now = opencode::usage();
    *last = Some((Instant::now(), now.clone()));
    now
}

/// For a card just drawn or a panel. `fresh` reads it again.
pub(crate) async fn usage(fresh: bool) -> Usage {
    let recent = if fresh { Duration::ZERO } else { RECENT };
    util::blocking(move || reading(recent))
        .await
        .unwrap_or_default()
}

/// Nothing is read unless its widget is there to show it.
fn followed(pins: &[config::PinnedApp]) -> bool {
    config::has_widget(pins, "ai", &|_| true)
}

/// The parts of the plan that were nearly used up, and when they start over.
/// Kept on this PC, so one that does it with Booki closed is told too.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Plan {
    at: i64,
    ends: Vec<i64>,
}

impl Plan {
    /// Takes in a reading. True when the plan can be used again.
    fn see(&mut self, windows: &[UsageWindow], now: i64) -> bool {
        let full: Vec<i64> = windows
            .iter()
            .filter(|one| one.percent >= NEARLY && one.resets_at > now)
            .map(|one| one.resets_at)
            .collect();
        let known = now - self.at <= REMEMBER && self.at <= now;
        // One part starting over is no use while another is used up.
        let back = known && full.is_empty() && self.ends.iter().any(|end| *end <= now);
        *self = Self {
            at: now,
            ends: full,
        };
        back
    }
}

fn file() -> PathBuf {
    config::config_dir().join("opencode-plan.json")
}

fn film_or_game() -> bool {
    #[cfg(windows)]
    let dock = crate::dock_window::anchor();
    #[cfg(not(windows))]
    let dock = 0;
    matches!(win::foreground_place(dock), "video" | "game")
}

fn in_use() -> (bool, u32) {
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        (
            win::system_events::DISPLAY_ON.load(Ordering::Relaxed),
            1 + u32::from(win::system_events::energy_saver()),
        )
    }
    #[cfg(not(windows))]
    {
        (true, 1)
    }
}

pub(crate) fn start() {
    let changes = config::changes();
    crate::util::quietly(move || {
        let mut plan: Plan = crate::sealed::read(&file())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut told: Option<Usage> = None;
        let mut waits = false;
        let mut due = Instant::now();
        loop {
            let cfg = config::snapshot();
            if !followed(&cfg.pinned) {
                (told, waits) = (None, false);
                due = Instant::now();
                if changes.recv().is_err() {
                    return;
                }
                continue;
            }
            let (display, slowdown) = in_use();
            if display && Instant::now() >= due {
                let now = reading(RECENT);
                if told.as_ref() != Some(&now) {
                    bar::hear(News::Coding(now.clone()));
                }
                // With no answer it says nothing of the plan: what was known is
                // still what is known.
                if !now.windows.is_empty() {
                    waits |= plan.see(&now.windows, crate::clock::now_ms() / 1000);
                    if let Ok(bytes) = serde_json::to_vec(&plan) {
                        let _ = crate::sealed::write(&file(), &bytes);
                    }
                }
                told = Some(now);
                due = Instant::now() + EVERY * slowdown;
            }
            waits &= cfg.notch_agents;
            if display && waits && !film_or_game() {
                waits = false;
                let says = crate::bar::word(crate::native_text::current(), "opencode.again");
                let note = crate::bar::Note::news("ai-opencode", says, Vec::new());
                crate::bar::say(note.of("ai"));
            }
            let pause = due.saturating_duration_since(Instant::now());
            let pause = match (display, waits) {
                (true, false) => pause,
                (true, true) => pause.min(IN_THE_WAY),
                (false, _) => IN_THE_WAY,
            };
            match changes.recv_timeout(pause) {
                Ok(()) => while changes.try_recv().is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(windows: &[(&str, f32, i64)]) -> Vec<UsageWindow> {
        let one = |(label, percent, resets_at): &(&str, f32, i64)| UsageWindow {
            label: (*label).into(),
            percent: *percent,
            resets_at: *resets_at,
        };
        windows.iter().map(one).collect()
    }

    #[test]
    fn a_plan_that_was_nearly_used_up_is_told_once_when_it_starts_over() {
        let full = plan(&[("5h", 96.0, 1_000), ("week", 40.0, 9_000)]);
        let mut kept = Plan::default();
        assert!(!kept.see(&full, 500), "the first look tells nothing");
        assert!(!kept.see(&full, 900));
        // Booki was closed meanwhile.
        let saved = serde_json::to_vec(&kept).unwrap();
        let mut kept: Plan = serde_json::from_slice(&saved).unwrap();
        let free = plan(&[("5h", 0.0, 0), ("week", 41.0, 9_000)]);
        assert!(kept.see(&free, 1_100));
        assert!(!kept.see(&free, 1_200));
    }

    #[test]
    fn little_use_a_plan_still_blocked_and_old_news_are_not_told() {
        let mut kept = Plan::default();
        kept.see(&plan(&[("5h", 30.0, 1_000)]), 500);
        assert!(!kept.see(&plan(&[("5h", 0.0, 0)]), 1_100));
        let week = plan(&[("5h", 100.0, 1_000), ("week", 99.0, 9_000)]);
        kept.see(&week, 500);
        let still = plan(&[("5h", 0.0, 0), ("week", 99.0, 9_000)]);
        assert!(!kept.see(&still, 1_100), "the week is still used up");
        kept.see(&week, 500);
        assert!(!kept.see(&[], 500 + REMEMBER + 1));
    }
}
