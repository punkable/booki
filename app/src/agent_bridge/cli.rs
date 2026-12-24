//! What runs when an agent calls Booki: its status line and its hooks.
use super::*;

/// Handles `--claude-statusline` / `--agent-hook <agent>` before any window
/// exists. Returns true when this process was such a call and must exit.
pub fn run_cli() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == STATUSLINE_ARG) {
        statusline();
        return true;
    }
    if args.iter().any(|a| a == CLEANUP_ARG) {
        cleanup();
        return true;
    }
    if let Some(i) = args.iter().position(|a| a == HOOK_ARG) {
        if let Some(agent) = args.get(i + 1).and_then(|id| Agent::from_id(id)) {
            hook(agent);
        }
        return true;
    }
    false
}

pub(super) fn stdin_text() -> String {
    let mut text = String::new();
    let _ = std::io::stdin()
        .take(4 * 1024 * 1024)
        .read_to_string(&mut text);
    text
}

/// The two plan windows from a status-line document, if it has them.
pub fn limits_from_status(input: &Value) -> Option<Value> {
    let limits = input.get("rate_limits")?;
    let window = |key: &str| {
        let w = limits.get(key)?;
        let percent = w.get("used_percentage")?.as_f64()?;
        let resets = w
            .get("resets_at")
            .or_else(|| w.get("reset_at"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        Some(json!({ "percent": percent.clamp(0.0, 100.0), "resets_at": resets }))
    };
    let five = window("five_hour");
    let seven = window("seven_day");
    if five.is_none() && seven.is_none() {
        return None;
    }
    Some(json!({ "five_hour": five, "seven_day": seven, "at": now_secs() }))
}

pub(super) fn statusline() {
    let input = stdin_text();
    let doc = serde_json::from_str::<Value>(&input).ok();
    let limits = doc.as_ref().and_then(limits_from_status);
    if let Some(dir) = dir() {
        if let Some(limits) = &limits {
            let _ = write_atomic(&dir.join("limits.json"), limits);
        }
        // For Settings to say whether Claude Code reaches Booki at all and
        // whether it sends the plan usage (only Pro/Max, after a reply).
        let _ = write_atomic(
            &dir.join("statusline-seen.json"),
            &json!({ "at": now_secs(), "parsed": doc.is_some(), "limits": limits.is_some() }),
        );
    }
    // The user's own status line keeps showing, fed the same document.
    let wrapped = dir()
        .and_then(|d| read_json(&d.join("statusline-wrapped.json")))
        .and_then(|v| v.get("command").and_then(Value::as_str).map(str::to_owned));
    if let Some(command) = wrapped {
        if let Some(out) = run_shell(&command, &input) {
            let _ = std::io::stdout().write_all(&out);
        }
    }
}

/// Runs a status-line command the way Claude Code would: with the shell it
/// was started from (Git Bash sets SHELL), otherwise cmd.
pub(super) fn run_shell(command: &str, input: &str) -> Option<Vec<u8>> {
    use std::process::{Command, Stdio};
    let mut cmd = match std::env::var_os("SHELL").filter(|s| !s.is_empty()) {
        Some(shell) => {
            let mut c = Command::new(shell);
            c.arg("-c").arg(command);
            c
        }
        None => {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(command);
            c
        }
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    child.wait_with_output().ok().map(|o| o.stdout)
}

/// The state a hook event means, or None for events that change nothing.
pub fn state_for_event(agent: Agent, event: &str, payload: &Value) -> Option<&'static str> {
    let text = |key: &str| payload.get(key).and_then(Value::as_str).unwrap_or("");
    match (agent, event) {
        (_, "UserPromptSubmit" | "PostToolUse" | "BeforeAgent" | "AfterTool")
        | (Agent::Cursor, "beforeSubmitPrompt" | "postToolUse") => Some("working"),
        (Agent::Codex, "PermissionRequest") => Some("waiting"),
        (Agent::Claude, "Notification") => {
            // Only a permission request waits on the user; the "still idle"
            // reminder after a finished turn does not.
            let kind = text("notification_type");
            let permission = kind == "permission_prompt"
                || (kind.is_empty() && text("message").to_ascii_lowercase().contains("permission"));
            permission.then_some("waiting")
        }
        (Agent::Gemini, "Notification") => {
            (text("notification_type") == "ToolPermission").then_some("waiting")
        }
        (Agent::Cursor, "stop") => Some(if text("status") == "error" {
            "error"
        } else {
            "done"
        }),
        (_, "Stop" | "AfterAgent") => Some("done"),
        (_, "SessionEnd") | (Agent::Cursor, "sessionEnd") => Some("idle"),
        _ => None,
    }
}

/// A file name from a session id, which comes from outside: only letters,
/// digits and dashes of it are used.
pub(super) fn session_file(agent: Agent, session: &str) -> String {
    let id: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(80)
        .collect();
    format!("{}_{id}.json", agent.id())
}

pub(super) fn forget_old_sessions(folder: &Path) {
    let old = std::time::Duration::from_secs(SESSION_TTL_SECS as u64);
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if age.is_some_and(|age| age > old) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub(super) fn hook(agent: Agent) {
    let input = stdin_text();
    let Ok(doc) = serde_json::from_str::<Value>(&input) else {
        return;
    };
    let event = doc
        .get("hook_event_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    let session = ["session_id", "conversation_id"]
        .iter()
        .find_map(|k| doc.get(*k).and_then(Value::as_str))
        .unwrap_or("default");
    let Some(state) = state_for_event(agent, event, &doc) else {
        return;
    };
    let Some(dir) = dir() else { return };
    // One file per session: agents run hooks in parallel, and a shared file
    // lost whichever event was written first.
    let sessions = dir.join("sessions");
    forget_old_sessions(&sessions);
    let _ = std::fs::remove_file(dir.join("sessions.json")); // before 1.2.1
    let path = sessions.join(session_file(agent, session));
    if state == "idle" {
        let _ = std::fs::remove_file(path);
    } else {
        let record = json!({ "agent": agent.id(), "state": state, "at": now_secs() });
        let _ = write_atomic(&path, &record);
    }
}
