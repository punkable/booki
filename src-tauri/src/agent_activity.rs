//! "Agents working in the notch": notices when Claude Code, Codex (the
//! ChatGPT coding agent on this PC), Cursor, or OpenCode is working, waiting,
//! or done.
//!
//! Privacy contract (same as `ai_usage`): only the tools' own session logs
//! (`*.jsonl`) are opened, read-only; no credential, token or auth file is
//! ever touched and nothing goes over the network. Of each log line only the
//! event type, stop reason and tool-call ids are deserialized; message text
//! is skipped by serde and never kept.
//!
//! How it works: a background thread polls every 1.5 s. Every few seconds it
//! re-finds the most recently written session file of each tool (directory
//! walk, stat only); in between it only stats that one file and, when it
//! grew, reads just the appended bytes. A small state machine per tool turns
//! the events into idle / working / waiting / done, and a Tauri event
//! (`booki://agent-activity`) goes out only when a tool's state changes.
//!
//! Exact signals vs heuristics:
//! - Claude working / done: exact. A user prompt, a tool result or an
//!   assistant message that is not finished means working; an assistant
//!   message with `stop_reason: "end_turn"` means done.
//! - Claude waiting for permission: HEURISTIC. Claude Code does not log the
//!   permission prompt. While it waits, the transcript holds an assistant
//!   `tool_use` with no matching `tool_result` and stops growing; we call it
//!   "waiting" after `WAIT_AFTER_MS` of that silence. A tool that simply runs
//!   long (a slow build) looks the same.
//! - Codex: `task_started` / `task_complete` / `turn_aborted` and the
//!   `*_approval_request` events are exact when the log carries them; without
//!   them the same pending-call + silence heuristic applies to
//!   `function_call` / `function_call_output` items.
//! - Stale: no writes for `STALE_MS` while "working" = idle, without a notice
//!   (the tool was closed or interrupted).
//! - Quiet end: HEURISTIC fallback for transcripts whose last reply carries
//!   no stop reason — no pending tool and `QUIET_DONE_MS` of silence after a
//!   reply counts as done.
//! - Claude desktop app: size only, its claude.ai IndexedDB log. Growth
//!   while it answers means working; HEURISTIC, as other writes there
//!   (opening a chat) also count.
//! - Cursor, OpenCode, Gemini CLI, Windsurf, Goose, Cline and Continue: size
//!   only. The file is never opened. Growth means working; a pause means
//!   waiting; a longer quiet means done. Auth, account and settings files
//!   are never named and never opened. Aider has no stable home session
//!   path, so it is not watched.
mod logs;
mod machine;
use logs::*;
pub(crate) use machine::*;

use serde::de::IgnoredAny;
use serde::Deserialize;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Mutex;

pub const EVENT: &str = "booki://agent-activity";
const POLL_MS: u64 = 1500;
/// With every tool idle the loop waits for a folder-change notice; this is
/// only the fallback for a missed one (or a root that cannot be watched).
const IDLE_MS: u64 = 15_000;
/// Re-find the newest session file every this many polls.
const DISCOVER_EVERY: u32 = 3;
/// Pending tool call + silence for this long = waiting (heuristic).
const WAIT_AFTER_MS: i64 = 6_000;
/// No writes for this long while working = idle, no notice.
const STALE_MS: i64 = 120_000;
/// Reply without a stop reason + silence = done (heuristic fallback).
const QUIET_DONE_MS: i64 = 30_000;
/// Cursor: growth stopped, but not long enough to call the turn finished.
const CURSOR_PAUSE_MS: i64 = 20_000;
/// Cursor: no growth for this long ends the turn. The file is never read.
const CURSOR_DONE_MS: i64 = 90_000;
/// How long "done" is reported before it settles to idle.
const DONE_HOLD_MS: i64 = 10_000;
/// Bytes of an already-existing file read to learn where it stands.
const SEED_BYTES: u64 = 256 * 1024;
/// Upper bound on appended bytes read per poll.
const MAX_READ: u64 = 8 * 1024 * 1024;

// ───────────────────────────── Watcher ─────────────────────────────

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static CURRENT: Mutex<Vec<Activity>> = Mutex::new(Vec::new());

/// Every tool that is not idle right now, for a window that just loaded.
pub fn current() -> Vec<Activity> {
    CURRENT.lock().map(|g| g.clone()).unwrap_or_default()
}

/// Starts the background watcher; `emit` receives each state change.
pub fn start(
    enabled: impl Fn() -> bool + Send + 'static,
    emit: impl Fn(&Activity) + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut watches = [
            Watch::new(Provider::Claude),
            Watch::new(Provider::Codex),
            Watch::new(Provider::Cursor),
            Watch::new(Provider::OpenCode),
            Watch::new(Provider::Gemini),
            Watch::new(Provider::Windsurf),
            Watch::new(Provider::Goose),
            Watch::new(Provider::Cline),
            Watch::new(Provider::Continue),
            Watch::new(Provider::ClaudeApp),
        ];
        let mut tick: u32 = 0;
        // Windows tells us when something under a log folder changes, so an
        // idle Booki reads nothing until a tool writes. Paths only: the
        // notice carries no file content, and roots never name credentials.
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if event.is_ok() {
                    let _ = tx.send(());
                }
            })
            .ok();
        let mut watched: HashSet<PathBuf> = HashSet::new();
        let mut woke = false;
        loop {
            let now = now_ms();
            let on = enabled();
            if on && tick % DISCOVER_EVERY == 0 {
                if let Some(w) = watcher.as_mut() {
                    use notify::Watcher;
                    // Booki's own hook records: a write there wakes the loop too.
                    for root in watches
                        .iter()
                        .flat_map(Watch::roots)
                        .chain(crate::agent_bridge::dir())
                    {
                        if watched.contains(&root) || !root.exists() {
                            continue;
                        }
                        let mode = if root.is_dir() {
                            notify::RecursiveMode::Recursive
                        } else {
                            notify::RecursiveMode::NonRecursive
                        };
                        if w.watch(&root, mode).is_ok() {
                            watched.insert(root);
                        }
                    }
                }
            }
            for watch in watches.iter_mut() {
                let change = if on {
                    let heavy = watch.provider.size_only()
                        && !matches!(watch.provider, Provider::Cursor | Provider::OpenCode);
                    // A notice may be a new session file: look for it now.
                    let due = (woke || tick % DISCOVER_EVERY == 0)
                        && (!heavy || !watch.has_file() || tick % (DISCOVER_EVERY * 4) == 0);
                    if due {
                        watch.discover(now);
                    }
                    watch.poll(now);
                    watch.change(now)
                } else {
                    watch.reset()
                };
                if let Some(activity) = change {
                    emit(&activity);
                }
            }
            if let Ok(mut current) = CURRENT.lock() {
                *current = watches
                    .iter()
                    .filter(|w| w.reported != State::Idle)
                    .map(Watch::activity)
                    .collect();
            }
            tick = tick.wrapping_add(1);
            // Busy tools need the clock (silence turns working into waiting or
            // done); idle ones only a notice. Without a watcher, keep polling.
            let busy = watches.iter().any(|w| w.reported != State::Idle);
            if busy || watcher.is_none() || watched.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
                woke = false;
            } else {
                woke = rx
                    .recv_timeout(std::time::Duration::from_millis(IDLE_MS))
                    .is_ok();
                // An app that writes all the time (Cursor's own state) still
                // costs at most one pass per poll interval.
                if woke {
                    std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
                }
            }
            // A burst of writes is one wake-up.
            while rx.try_recv().is_ok() {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interrupted_turn_outranks_an_older_hook() {
        let mut m = Machine::new(Provider::Claude);
        m.feed(br#"{"type":"user","message":{"content":"go"}}"#, 1_000);
        assert!(!m.ended_after(500), "still working");
        m.feed(
            br#"{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#,
            9_000,
        );
        assert!(m.ended_after(5_000));
        assert!(!m.ended_after(10_000), "a newer prompt speaks for itself");
    }

    fn feed_all(m: &mut Machine, lines: &[&str], at: i64) {
        for l in lines {
            m.feed(l.as_bytes(), at);
        }
    }

    #[test]
    fn claude_working_waiting_done() {
        let mut m = Machine::new(Provider::Claude);
        feed_all(
            &mut m,
            &[r#"{"type":"user","message":{"role":"user","content":"secret prompt"}}"#],
            1_000,
        );
        assert_eq!(m.state(1_500), State::Working);
        feed_all(
            &mut m,
            &[
                r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"x"}}]}}"#,
            ],
            2_000,
        );
        assert_eq!(m.state(4_000), State::Working);
        // Unanswered tool call + silence: the permission prompt (heuristic).
        assert_eq!(m.state(2_000 + WAIT_AFTER_MS), State::Waiting);
        feed_all(
            &mut m,
            &[
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"out"}]}}"#,
            ],
            20_000,
        );
        assert_eq!(m.state(30_000), State::Working);
        feed_all(
            &mut m,
            &[
                r#"{"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"all done"}]}}"#,
            ],
            31_000,
        );
        assert_eq!(m.state(32_000), State::Done);
        assert_eq!(m.state(31_000 + DONE_HOLD_MS), State::Idle);
    }

    #[test]
    fn claude_goes_stale_and_handles_interrupts() {
        let mut m = Machine::new(Provider::Claude);
        feed_all(
            &mut m,
            &[r#"{"type":"user","message":{"content":"go"}}"#],
            0,
        );
        assert_eq!(m.state(STALE_MS), State::Idle);
        feed_all(
            &mut m,
            &[r#"{"type":"user","message":{"content":"go"}}"#],
            0,
        );
        feed_all(
            &mut m,
            &[
                r#"{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#,
            ],
            10,
        );
        assert_eq!(m.state(20), State::Idle);
        // Garbage and unrelated lines change nothing.
        feed_all(&mut m, &["not json", r#"{"type":"summary"}"#], 30);
        assert_eq!(m.state(40), State::Idle);
    }

    #[test]
    fn codex_started_approval_complete() {
        let mut m = Machine::new(Provider::Codex);
        feed_all(
            &mut m,
            &[r#"{"timestamp":"t","type":"event_msg","payload":{"type":"task_started"}}"#],
            0,
        );
        assert_eq!(m.state(100), State::Working);
        feed_all(
            &mut m,
            &[
                r#"{"type":"event_msg","payload":{"type":"exec_approval_request","call_id":"c1","command":["rm"]}}"#,
            ],
            200,
        );
        assert_eq!(m.state(300), State::Waiting);
        feed_all(
            &mut m,
            &[
                r#"{"type":"response_item","payload":{"type":"function_call","call_id":"c1","name":"shell"}}"#,
                r#"{"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"x"}}"#,
            ],
            1_000,
        );
        assert_eq!(m.state(1_200), State::Working);
        feed_all(
            &mut m,
            &[
                r#"{"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"hi"}}"#,
            ],
            2_000,
        );
        assert_eq!(m.state(2_100), State::Done);
    }

    #[test]
    fn watcher_reads_appends_and_announces_changes_once() {
        let dir = std::env::temp_dir().join(format!("booki-agent-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("s.jsonl");
        std::fs::write(&path, "").unwrap();
        let mut w = Watch::new(Provider::Codex);
        w.path = Some(path.clone());
        w.seed(0);
        assert_eq!(w.change(0), None);
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        // A line split across two polls is only read once complete.
        f.write_all(br#"{"type":"event_msg","payload":{"type":"task_st"#)
            .unwrap();
        w.poll(1_000);
        assert_eq!(w.change(1_000), None);
        f.write_all(b"arted\"}}\n").unwrap();
        w.poll(2_000);
        assert_eq!(w.change(2_000).map(|a| a.state), Some("working"));
        assert_eq!(w.change(2_500), None);
        f.write_all(b"{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\"}}\n")
            .unwrap();
        w.poll(3_000);
        assert_eq!(w.change(3_000).map(|a| a.state), Some("done"));
        // Truncation starts over without inventing a notice.
        std::fs::write(&path, "").unwrap();
        w.poll(4_000);
        assert_eq!(w.change(4_000).map(|a| a.state), Some("idle"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_error_is_not_a_success_and_new_work_clears_it() {
        let mut m = Machine::new(Provider::Codex);
        m.feed(
            br#"{"type":"event_msg","payload":{"type":"task_started"}}"#,
            1_000,
        );
        m.feed(
            br#"{"type":"event_msg","payload":{"type":"error","message":"ignored"}}"#,
            2_000,
        );
        assert_eq!(m.state(2_001), State::Error);
        assert_eq!(m.state(2_000 + DONE_HOLD_MS), State::Idle);
        m.feed(
            br#"{"type":"event_msg","payload":{"type":"task_started"}}"#,
            3_000,
        );
        assert_eq!(m.state(3_001), State::Working);
    }

    #[test]
    fn cursor_follows_file_growth_without_reading_it() {
        let mut m = Machine::new(Provider::Cursor);
        m.note_growth(1_000);
        assert_eq!(m.state(5_000), State::Working);
        assert_eq!(m.state(1_000 + CURSOR_PAUSE_MS), State::Waiting);
        m.finish(1_000 + CURSOR_DONE_MS);
        assert_eq!(m.state(1_000 + CURSOR_DONE_MS), State::Done);
        let mut o = Machine::new(Provider::OpenCode);
        o.note_growth(1_000);
        assert_eq!(o.state(1_000 + CURSOR_PAUSE_MS), State::Waiting);
        let mut g = Machine::new(Provider::Gemini);
        g.note_growth(1_000);
        assert_eq!(g.state(1_000 + CURSOR_PAUSE_MS), State::Waiting);
    }

    #[test]
    fn cursor_text_transcripts_exclude_neighboring_terminal_and_mcp_files() {
        let root = std::env::temp_dir().join(format!("booki-cursor-roots-{}", std::process::id()));
        let project = root.join("example-project");
        std::fs::create_dir_all(project.join("agent-transcripts")).unwrap();
        std::fs::create_dir_all(project.join("terminals")).unwrap();
        std::fs::create_dir_all(project.join("mcps")).unwrap();
        std::fs::write(project.join("agent-transcripts/turn.txt"), b"example event").unwrap();
        std::fs::write(project.join("terminals/output.txt"), b"not an agent").unwrap();
        std::fs::write(project.join("mcps/tools.json"), b"{}").unwrap();
        let roots = cursor_project_roots(&root);
        assert_eq!(roots, vec![project.join("agent-transcripts")]);
        let found = newest_session(&roots).unwrap().0;
        assert_eq!(found.file_name().unwrap(), "turn.txt");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn session_walk_skips_auth_and_settings() {
        let dir = std::env::temp_dir().join(format!("booki-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("auth")).unwrap();
        std::fs::write(dir.join("auth").join("auth.json"), b"nope").unwrap();
        std::fs::write(dir.join("settings.json"), b"{}").unwrap();
        std::fs::write(dir.join("chats.json"), b"{}").unwrap();
        let found = newest_session(std::slice::from_ref(&dir)).map(|(p, _)| p);
        assert_eq!(found.unwrap().file_name().unwrap(), "chats.json");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn size_watch_detects_equal_length_database_writes_without_reading_content() {
        let path =
            std::env::temp_dir().join(format!("booki-agent-mtime-{}.db", std::process::id()));
        std::fs::write(&path, b"fixture database bytes").unwrap();
        let mut watch = Watch::new(Provider::OpenCode);
        watch.path = Some(path.clone());
        watch.seed(1000);
        // Simulate an earlier metadata observation, with the same byte length.
        watch.modified = Some(std::time::UNIX_EPOCH);
        watch.poll_size(2000);
        assert_eq!(watch.machine.state(2001), State::Working);
        let written = watch.machine.last_write;
        watch.poll_size(3000);
        assert_eq!(watch.machine.last_write, written);
        std::fs::remove_file(path).unwrap();
    }
}
