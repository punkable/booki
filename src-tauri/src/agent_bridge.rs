//! Opt-in bridge to AI coding agents, the way notch apps and usage bars do
//! it, without credentials and without the network.
//!
//! * Claude Code status line: Claude Code hands its status-line command a
//!   JSON document on stdin that includes the plan's real 5-hour and 7-day
//!   usage (`rate_limits`). Booki registers itself as that command, keeps
//!   only those percentages and reset times, and runs the user's own status
//!   line (if any) so it keeps showing.
//! * Hooks (Claude Code, Codex, Gemini CLI, Cursor): each agent runs a
//!   command on prompt, tool use, permission requests and stop. Booki
//!   records only the event kind per session, so "working", "waiting for
//!   permission" and "done" are exact instead of guessed from log silence.
//!
//! What is written: `%LOCALAPPDATA%\Booki\agents\limits.json` and
//! one small
//! file per session under `sessions`. Prompts, paths, tool input and transcripts on stdin are
//! never kept. Each agent's config file is backed up once before the first
//! change and only Booki's own entries are added or removed.

mod cli;
mod install;
pub(crate) use cli::*;
pub(crate) use install::*;

use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const STATUSLINE_ARG: &str = "--claude-statusline";
const HOOK_ARG: &str = "--agent-hook";
/// The uninstaller runs this so no agent keeps calling a program that is gone.
const CLEANUP_ARG: &str = "--agent-cleanup";
/// A recorded session counts for this long without a new event.
const SESSION_TTL_SECS: i64 = 2 * 3600;
/// Interrupting a turn or closing the terminal sends no event. After this long
/// without one, "working" and "waiting" are no longer taken at their word.
const WORKING_TTL_SECS: i64 = 10 * 60;
const WAITING_TTL_SECS: i64 = 30 * 60;
/// "Done" shows this long after the stop event, then the session is idle.
const DONE_SECS: i64 = 10;

/// The agents with a hook system, each with its own file and event names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    Cursor,
}

pub const AGENTS: [Agent; 4] = [Agent::Claude, Agent::Codex, Agent::Gemini, Agent::Cursor];

impl Agent {
    pub fn id(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Gemini => "gemini",
            Agent::Cursor => "cursor",
        }
    }

    fn from_id(id: &str) -> Option<Agent> {
        AGENTS.into_iter().find(|a| a.id() == id)
    }

    /// The agent's home folder, when it is installed for this user.
    fn home(self) -> Option<PathBuf> {
        let home = dirs::home_dir();
        let candidates: Vec<PathBuf> = match self {
            Agent::Claude => crate::ai_usage::claude_dirs(),
            Agent::Codex => crate::ai_usage::codex_homes(),
            Agent::Gemini => home.map(|h| vec![h.join(".gemini")]).unwrap_or_default(),
            Agent::Cursor => home.map(|h| vec![h.join(".cursor")]).unwrap_or_default(),
        };
        candidates
            .iter()
            .find(|d| d.join(self.file_name()).is_file())
            .or_else(|| candidates.iter().find(|d| d.is_dir()))
            .cloned()
    }

    fn file_name(self) -> &'static str {
        match self {
            Agent::Claude | Agent::Gemini => "settings.json",
            Agent::Codex | Agent::Cursor => "hooks.json",
        }
    }

    fn config_path(self) -> Option<PathBuf> {
        self.home().map(|d| d.join(self.file_name()))
    }

    /// Events Booki listens to, as each agent names them.
    fn events(self) -> &'static [&'static str] {
        match self {
            Agent::Claude => &[
                "UserPromptSubmit",
                "PostToolUse",
                "Notification",
                "Stop",
                "SessionEnd",
            ],
            Agent::Codex => &[
                "UserPromptSubmit",
                "PostToolUse",
                "PermissionRequest",
                "Stop",
            ],
            Agent::Gemini => &[
                "BeforeAgent",
                "AfterTool",
                "Notification",
                "AfterAgent",
                "SessionEnd",
            ],
            Agent::Cursor => &["beforeSubmitPrompt", "postToolUse", "stop", "sessionEnd"],
        }
    }

    /// The hook entry Booki adds for one event.
    fn entry(self, event: &str, command: &str) -> Value {
        match self {
            // Cursor lists commands directly under the event.
            Agent::Cursor => json!({ "command": command }),
            _ => {
                // Gemini counts the timeout in milliseconds, the others in seconds.
                let timeout = if self == Agent::Gemini { 5000 } else { 5 };
                let mut group = json!({ "hooks": [{ "type": "command", "command": command, "timeout": timeout }] });
                if matches!(event, "PostToolUse" | "AfterTool") {
                    group["matcher"] = json!("*");
                }
                group
            }
        }
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Booki's own folder for what the bridge writes.
pub fn dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("Booki").join("agents"))
}

fn write_atomic(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("booki-tmp{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec_pretty(value).unwrap_or_default())?;
    std::fs::rename(&tmp, path)
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

// ───────────────────────── Command-line entry ─────────────────────────

// ───────────────────────── Reading (inside Booki) ─────────────────────────

/// Claude's plan windows from the last status line, while still current.
pub fn plan_windows(now: i64) -> Vec<crate::ai_usage::UsageWindow> {
    let Some(doc) = dir().and_then(|d| read_json(&d.join("limits.json"))) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, label) in [("five_hour", "5h"), ("seven_day", "week")] {
        let Some(w) = doc.get(key).filter(|w| !w.is_null()) else {
            continue;
        };
        let resets_at = w.get("resets_at").and_then(Value::as_i64).unwrap_or(0);
        // A window that has already reset says nothing about now.
        if resets_at > 0 && resets_at <= now {
            continue;
        }
        if let Some(percent) = w.get("percent").and_then(Value::as_f64) {
            out.push(crate::ai_usage::UsageWindow {
                label: label.to_owned(),
                percent,
                resets_at,
            });
        }
    }
    out
}

/// What an agent's own hooks last said, and when (Unix seconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookState {
    pub state: &'static str,
    pub at: i64,
}

/// An agent's state from its hooks across sessions: waiting beats working, a
/// fresh stop shows as done. None when they have nothing current to say (not
/// installed, never run, or gone quiet), so its logs decide instead.
pub fn hook_state(agent_id: &str, now_ms: i64) -> Option<HookState> {
    let agent = Agent::from_id(agent_id)?;
    if !installed_cached(agent) {
        return None;
    }
    let prefix = format!("{}_", agent.id());
    let records = std::fs::read_dir(dir()?.join("sessions"))
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(&prefix) && name.ends_with(".json")
        })
        .filter_map(|entry| read_json(&entry.path()))
        .collect::<Vec<_>>();
    strongest(&records, now_ms / 1000)
}

fn strongest(records: &[Value], now: i64) -> Option<HookState> {
    let rank = |s: &str| match s {
        "waiting" => 4,
        "error" => 3,
        "working" => 2,
        "done" => 1,
        _ => 0,
    };
    records
        .iter()
        .filter_map(|v| {
            let at = v.get("at").and_then(Value::as_i64)?;
            let age = now - at;
            let state = match v.get("state").and_then(Value::as_str)? {
                "waiting" if age < WAITING_TTL_SECS => "waiting",
                "working" if age < WORKING_TTL_SECS => "working",
                "waiting" | "working" => return None,
                "done" if age < DONE_SECS => "done",
                "error" if age < DONE_SECS => "error",
                _ if age < SESSION_TTL_SECS => "idle",
                _ => return None,
            };
            Some(HookState { state, at })
        })
        .max_by_key(|h| (rank(h.state), h.at))
}

/// Per agent: 0 unknown, 1 installed, 2 not installed. Reset on every change.
static INSTALLED: [std::sync::atomic::AtomicU8; 4] =
    [const { std::sync::atomic::AtomicU8::new(0) }; 4];
fn installed_cached(agent: Agent) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let slot = &INSTALLED[AGENTS.iter().position(|a| *a == agent).unwrap_or(0)];
    match slot.load(Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let on = agent
                .config_path()
                .and_then(|p| read_json(&p))
                .is_some_and(|doc| hooks_present(agent, &doc));
            slot.store(if on { 1 } else { 2 }, Relaxed);
            on
        }
    }
}

// ───────────────────────── Agent config files ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_agent_is_not_working_forever() {
        let now = 100_000;
        let rec =
            |state: &str, age: i64| json!({ "agent": "claude", "state": state, "at": now - age });
        let state = |records: &[Value]| strongest(records, now).map(|h| h.state);
        assert_eq!(state(&[]), None, "nothing recorded: the logs decide");
        assert_eq!(state(&[rec("working", 60)]), Some("working"));
        // The terminal was closed mid-turn.
        assert_eq!(state(&[rec("working", WORKING_TTL_SECS)]), None);
        assert_eq!(state(&[rec("waiting", WORKING_TTL_SECS)]), Some("waiting"));
        assert_eq!(state(&[rec("waiting", WAITING_TTL_SECS)]), None);
        // A dead session does not hide a live one.
        assert_eq!(
            state(&[rec("waiting", WAITING_TTL_SECS), rec("working", 5)]),
            Some("working")
        );
        assert_eq!(state(&[rec("done", 3), rec("working", 5)]), Some("working"));
        assert_eq!(state(&[rec("done", 3)]), Some("done"));
        assert_eq!(state(&[rec("done", 60)]), Some("idle"));
    }

    #[test]
    fn session_files_never_leave_their_folder() {
        assert_eq!(session_file(Agent::Claude, "ab-12"), "claude_ab-12.json");
        assert_eq!(session_file(Agent::Codex, "../..\\x/y"), "codex_xy.json");
    }

    #[test]
    fn status_line_keeps_only_the_plan_windows() {
        let doc = json!({
            "session_id": "s", "cwd": "C:/private", "transcript_path": "C:/t.jsonl",
            "rate_limits": { "five_hour": { "used_percentage": 42.5, "resets_at": 1_900_000_000 },
                             "seven_day": { "used_percentage": 120, "resets_at": 1_900_500_000 } }
        });
        let limits = limits_from_status(&doc).unwrap();
        assert_eq!(limits["five_hour"]["percent"], 42.5);
        assert_eq!(limits["seven_day"]["percent"], 100.0);
        let text = limits.to_string();
        assert!(!text.contains("private") && !text.contains("transcript"));
        assert!(limits_from_status(&json!({ "model": {} })).is_none());
    }

    #[test]
    fn hook_events_map_to_states_per_agent() {
        let none = json!({});
        assert_eq!(
            state_for_event(Agent::Claude, "UserPromptSubmit", &none),
            Some("working")
        );
        assert_eq!(state_for_event(Agent::Claude, "Stop", &none), Some("done"));
        assert_eq!(
            state_for_event(
                Agent::Claude,
                "Notification",
                &json!({ "notification_type": "permission_prompt" })
            ),
            Some("waiting")
        );
        assert_eq!(
            state_for_event(
                Agent::Claude,
                "Notification",
                &json!({ "notification_type": "idle_prompt" })
            ),
            None
        );
        assert_eq!(
            state_for_event(
                Agent::Claude,
                "Notification",
                &json!({ "message": "Claude needs your permission to use Bash" })
            ),
            Some("waiting")
        );
        assert_eq!(
            state_for_event(Agent::Codex, "PermissionRequest", &none),
            Some("waiting")
        );
        assert_eq!(
            state_for_event(Agent::Gemini, "BeforeAgent", &none),
            Some("working")
        );
        assert_eq!(
            state_for_event(
                Agent::Gemini,
                "Notification",
                &json!({ "notification_type": "ToolPermission" })
            ),
            Some("waiting")
        );
        assert_eq!(
            state_for_event(Agent::Gemini, "AfterAgent", &none),
            Some("done")
        );
        assert_eq!(
            state_for_event(Agent::Cursor, "beforeSubmitPrompt", &none),
            Some("working")
        );
        assert_eq!(
            state_for_event(Agent::Cursor, "stop", &json!({ "status": "error" })),
            Some("error")
        );
        assert_eq!(
            state_for_event(Agent::Cursor, "stop", &json!({ "status": "completed" })),
            Some("done")
        );
        assert_eq!(state_for_event(Agent::Claude, "SubagentStop", &none), None);
    }

    #[test]
    fn statusline_wraps_and_restores_the_users_own() {
        let mut s = json!({ "model": "x", "statusLine": { "type": "command", "command": "~/.claude/line.sh", "padding": 0 } });
        let map = s.as_object_mut().unwrap();
        let mut wrapped = None;
        apply_statusline(map, true, "\"B\" --claude-statusline", &mut wrapped);
        assert_eq!(wrapped.as_deref(), Some("~/.claude/line.sh"));
        assert_eq!(map["statusLine"]["command"], "\"B\" --claude-statusline");
        assert_eq!(map["statusLine"]["padding"], 0);
        apply_statusline(map, true, "\"B\" --claude-statusline", &mut wrapped);
        assert_eq!(
            wrapped.as_deref(),
            Some("~/.claude/line.sh"),
            "turning it on twice keeps the user's"
        );
        apply_statusline(map, false, "\"B\" --claude-statusline", &mut wrapped);
        assert_eq!(map["statusLine"]["command"], "~/.claude/line.sh");
        assert_eq!(map["model"], "x");
    }

    #[test]
    fn hooks_are_added_once_and_removed_without_touching_others() {
        let mut s = json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "notify-me" }] }] } });
        let map = s.as_object_mut().unwrap();
        apply_hooks(Agent::Claude, map, true, "\"B\" --agent-hook claude");
        apply_hooks(Agent::Claude, map, true, "\"B\" --agent-hook claude");
        assert_eq!(map["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert!(hooks_present(Agent::Claude, &Value::Object(map.clone())));
        apply_hooks(Agent::Claude, map, false, "\"B\" --agent-hook claude");
        assert_eq!(
            map["hooks"]["Stop"],
            json!([{ "hooks": [{ "type": "command", "command": "notify-me" }] }])
        );
        assert!(map["hooks"].get("UserPromptSubmit").is_none());
    }

    #[test]
    fn cursor_hooks_are_flat_and_versioned() {
        let mut s = json!({ "hooks": { "stop": [{ "command": "./mine.sh" }] } });
        let map = s.as_object_mut().unwrap();
        apply_hooks(Agent::Cursor, map, true, "\"B\" --agent-hook cursor");
        assert_eq!(map["version"], 1);
        assert_eq!(
            map["hooks"]["stop"][1],
            json!({ "command": "\"B\" --agent-hook cursor" })
        );
        assert!(hooks_present(Agent::Cursor, &Value::Object(map.clone())));
        apply_hooks(Agent::Cursor, map, false, "\"B\" --agent-hook cursor");
        assert_eq!(map["hooks"]["stop"], json!([{ "command": "./mine.sh" }]));
    }

    #[test]
    fn gemini_timeout_is_in_milliseconds() {
        let mut s = json!({});
        let map = s.as_object_mut().unwrap();
        apply_hooks(Agent::Gemini, map, true, "\"B\" --agent-hook gemini");
        assert_eq!(map["hooks"]["AfterTool"][0]["hooks"][0]["timeout"], 5000);
        assert_eq!(map["hooks"]["AfterTool"][0]["matcher"], "*");
    }
}
