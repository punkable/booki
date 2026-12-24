//! How much of each AI plan is spent, followed while the AI widget is on the
//! dock, in sight or not. The reading is told when it changes, and once when a
//! plan someone had nearly used up starts over.
use crate::ai_usage::{self, ProviderUsage};
use crate::{config, snapshot, util, win};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const EVERY: Duration = Duration::from_secs(300);
/// A film or a game is in front: it can wait, and is looked at this often.
const IN_THE_WAY: Duration = Duration::from_secs(20);
/// Two asked within this time get the same answer.
const RECENT: Duration = Duration::from_secs(60);
/// Below this nobody was waiting for the plan to start over.
const NEARLY: f64 = 80.0;
/// What was known this long ago says nothing of today.
const REMEMBER: i64 = 8 * 86_400;

static LAST: Mutex<Option<(Instant, Vec<ProviderUsage>)>> = Mutex::new(None);

/// Reading the logs takes a moment: whoever asks meanwhile waits for the same.
fn reading(recent: Duration) -> Vec<ProviderUsage> {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = &*last {
        if at.elapsed() < recent {
            return list.clone();
        }
    }
    let list = ai_usage::usage();
    *last = Some((Instant::now(), list.clone()));
    list
}

/// The plans, for a card just drawn or a panel. `fresh` reads them again.
#[tauri::command]
pub(crate) async fn ai_usage(fresh: Option<bool>) -> Vec<ProviderUsage> {
    let recent = if fresh.unwrap_or(false) {
        Duration::ZERO
    } else {
        RECENT
    };
    util::blocking(move || reading(recent))
        .await
        .unwrap_or_default()
}

/// Nobody's logs are read unless a widget shows them.
fn followed(pins: &[config::PinnedApp]) -> bool {
    config::has_widget(pins, "ai", &|pin| {
        let view = pin.style.as_ref().and_then(|style| style.get("aiView"));
        view.and_then(serde_json::Value::as_str) != Some("activity")
    })
}

/// A part of a plan that was nearly used up, and when it starts over.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Spent {
    id: String,
    name: String,
    label: String,
    resets_at: i64,
}

/// Kept on this PC, so one that starts over with Booki closed is told too.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Plans {
    at: i64,
    spent: Vec<Spent>,
}

impl Plans {
    /// Takes in a reading; the names of the plans that have started over.
    fn see(&mut self, list: &[ProviderUsage], now: i64) -> Vec<String> {
        let mut back: Vec<String> = Vec::new();
        if now - self.at <= REMEMBER && self.at <= now {
            for spent in self.spent.iter().filter(|spent| spent.resets_at <= now) {
                // One part starting over is no use while another is used up.
                let blocked = list.iter().any(|provider| {
                    provider.id == spent.id
                        && provider
                            .windows
                            .iter()
                            .any(|w| w.percent >= NEARLY && w.resets_at > now)
                });
                if !blocked && !back.contains(&spent.name) {
                    back.push(spent.name.clone());
                }
            }
        }
        self.at = now;
        self.spent = list
            .iter()
            .flat_map(|provider| {
                provider
                    .windows
                    .iter()
                    .filter(|w| w.percent >= NEARLY && w.resets_at > now)
                    .map(|w| Spent {
                        id: provider.id.into(),
                        name: provider.name.into(),
                        label: w.label.clone(),
                        resets_at: w.resets_at,
                    })
            })
            .collect();
        back
    }
}

fn file() -> PathBuf {
    config::config_dir().join("ai-plans.json")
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

pub(crate) fn start(app: &AppHandle) {
    let app = app.clone();
    let changes = config::changes();
    std::thread::spawn(move || {
        let mut plans: Plans = std::fs::read(file())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut told: Vec<ProviderUsage> = Vec::new();
        let mut waiting: VecDeque<String> = VecDeque::new();
        let mut due = Instant::now();
        loop {
            let cfg = config::snapshot();
            if !followed(&cfg.pinned) {
                told.clear();
                waiting.clear();
                due = Instant::now();
                if changes.recv().is_err() {
                    return;
                }
                continue;
            }
            let (display, slowdown) = in_use();
            if display && Instant::now() >= due {
                let list = reading(RECENT);
                if list != told {
                    let _ = app.emit("booki://ai-usage-changed", &list);
                    told.clone_from(&list);
                }
                let back = plans.see(&list, crate::clock::now_ms() / 1000);
                if cfg.notch_agents {
                    waiting.extend(back);
                }
                if let Ok(bytes) = serde_json::to_vec(&plans) {
                    let _ = snapshot::write_bytes(&file(), &bytes);
                }
                due = Instant::now() + EVERY * slowdown;
            }
            if !cfg.notch_agents {
                waiting.clear();
            }
            if display && !waiting.is_empty() && !film_or_game() {
                if let Some(name) = waiting.pop_front() {
                    let says = crate::bar::word(crate::native_text::current(), "notch.usageReady");
                    let note = crate::bar::Note::news(
                        "sparkles",
                        says.replace("{agent}", &name.to_string()),
                        Vec::new(),
                    );
                    if !crate::bar::say(note.of("ai")) {
                        crate::page::tell(&app, "dock", "booki://ai-plan-back", name.into());
                    }
                }
            }
            let pause = due.saturating_duration_since(Instant::now());
            let pause = match (display, waiting.is_empty()) {
                (true, true) => pause,
                (true, false) => pause.min(IN_THE_WAY),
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
    use crate::ai_usage::UsageWindow;

    fn plan(name: &'static str, windows: &[(&str, f64, i64)]) -> ProviderUsage {
        ProviderUsage {
            id: name,
            name,
            detected: true,
            windows: windows
                .iter()
                .map(|(label, percent, resets_at)| UsageWindow {
                    label: label.to_string(),
                    percent: *percent,
                    resets_at: *resets_at,
                })
                .collect(),
            block: None,
            week_tokens: 0,
            last_activity: 0,
        }
    }

    #[test]
    fn a_plan_that_was_nearly_used_up_is_told_once_when_it_starts_over() {
        let mut plans = Plans::default();
        let full = [plan("Codex", &[("5h", 96.0, 1_000), ("week", 40.0, 9_000)])];
        assert!(
            plans.see(&full, 500).is_empty(),
            "the first look tells nothing"
        );
        assert!(plans.see(&full, 900).is_empty());
        // Booki was closed meanwhile.
        let saved = serde_json::to_vec(&plans).unwrap();
        let mut plans: Plans = serde_json::from_slice(&saved).unwrap();
        let free = [plan("Codex", &[("5h", 0.0, 0), ("week", 41.0, 9_000)])];
        assert_eq!(plans.see(&free, 1_100), ["Codex"]);
        assert!(plans.see(&free, 1_200).is_empty());
    }

    #[test]
    fn little_use_a_plan_still_blocked_and_old_news_are_not_told() {
        let mut plans = Plans::default();
        plans.see(&[plan("Codex", &[("5h", 30.0, 1_000)])], 500);
        assert!(plans
            .see(&[plan("Codex", &[("5h", 0.0, 0)])], 1_100)
            .is_empty());

        let week = [plan(
            "Claude",
            &[("5h", 100.0, 1_000), ("week", 99.0, 9_000)],
        )];
        plans.see(&week, 500);
        let still = [plan("Claude", &[("5h", 0.0, 0), ("week", 99.0, 9_000)])];
        assert!(
            plans.see(&still, 1_100).is_empty(),
            "the week is still used up"
        );

        plans.see(&week, 500);
        assert!(plans.see(&[], 500 + REMEMBER + 1).is_empty());
    }

    #[test]
    fn only_a_widget_that_shows_usage_has_the_logs_read() {
        let pins = |json| -> Vec<config::PinnedApp> { serde_json::from_value(json).unwrap() };
        let ai = |style| serde_json::json!({ "id": "a", "kind": "widget", "widget": "ai", "style": style });
        assert!(!followed(&[]));
        assert!(followed(&pins(serde_json::json!([ai(
            serde_json::Value::Null
        )]))));
        assert!(!followed(&pins(serde_json::json!([ai(
            serde_json::json!({ "aiView": "activity" })
        )]))));
        let inside = serde_json::json!([{ "id": "g", "kind": "group", "children": [ai(serde_json::json!({ "aiView": "both" }))] }]);
        assert!(followed(&pins(inside)));
    }
}
