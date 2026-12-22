//! From a session log's lines to what the agent is doing.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    Codex,
    /// Cursor's agent. Booki only watches whether a transcript file grows.
    /// The file is never opened, so chats and keys stay unread.
    Cursor,
    /// OpenCode. Same size-only contract as Cursor: the database growing
    /// means a turn is in progress. Auth files are never opened.
    OpenCode,
    /// Gemini CLI. Size of a session file under `~/.gemini/tmp`.
    Gemini,
    /// Windsurf / Codeium cascade. Size only, under `~/.codeium/windsurf`.
    Windsurf,
    /// Goose. Size of a session file, never its config.
    Goose,
    /// Cline, in the editor's globalStorage tasks folder.
    Cline,
    /// Continue. Size of a file under `~/.continue/sessions`.
    Continue,
    /// The Claude desktop app. It keeps no activity log, but while it
    /// answers its claude.ai IndexedDB write-ahead log grows. Size only; the
    /// file is never opened.
    ClaudeApp,
}

impl Provider {
    pub(super) fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Cursor => "cursor",
            Provider::OpenCode => "opencode",
            Provider::Gemini => "gemini",
            Provider::Windsurf => "windsurf",
            Provider::Goose => "goose",
            Provider::Cline => "cline",
            Provider::Continue => "continue",
            Provider::ClaudeApp => "claude-app",
        }
    }

    /// These tools are noticed by file size. Their bytes are never read.
    pub(super) fn size_only(self) -> bool {
        !matches!(self, Provider::Claude | Provider::Codex)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Working,
    Waiting,
    Done,
    Error,
}

impl State {
    pub(super) fn id(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Working => "working",
            State::Waiting => "waiting",
            State::Done => "done",
            State::Error => "error",
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Activity {
    pub provider: &'static str,
    pub state: &'static str,
    /// When this state began, Unix milliseconds.
    pub since: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Working,
    /// The log itself says an approval is pending (Codex).
    Approval,
    Done,
    Error,
}

/// The per-tool state machine. Times are Unix milliseconds.
#[derive(Debug)]
pub struct Machine {
    pub(super) provider: Provider,
    pub(super) phase: Phase,
    /// Tool-call ids announced but not answered yet.
    pub(super) pending: HashSet<String>,
    /// The last event was the agent's reply (not a prompt or tool result).
    pub(super) after_reply: bool,
    pub(super) last_write: i64,
    pub(super) done_at: i64,
}

impl Machine {
    pub fn new(provider: Provider) -> Self {
        Machine {
            provider,
            phase: Phase::Idle,
            pending: HashSet::new(),
            after_reply: false,
            last_write: 0,
            done_at: 0,
        }
    }

    /// Feeds one complete log line written at `now`.
    pub fn feed(&mut self, line: &[u8], now: i64) {
        self.last_write = self.last_write.max(now);
        match self.provider {
            Provider::Claude => self.feed_claude(line, now),
            Provider::Codex => self.feed_codex(line, now),
            Provider::Cursor
            | Provider::OpenCode
            | Provider::Gemini
            | Provider::Windsurf
            | Provider::Goose
            | Provider::Cline
            | Provider::Continue
            | Provider::ClaudeApp => {}
        }
    }

    /// Cursor only: the transcript got longer. The bytes themselves are not read.
    pub fn note_growth(&mut self, now: i64) {
        self.last_write = now;
        self.pending.clear();
        self.after_reply = false;
        self.phase = Phase::Working;
    }

    pub(super) fn work(&mut self) {
        if self.phase != Phase::Working {
            self.phase = Phase::Working;
        }
    }

    pub(super) fn finish(&mut self, now: i64) {
        self.pending.clear();
        self.after_reply = false;
        self.phase = Phase::Done;
        self.done_at = now;
    }

    pub(super) fn rest(&mut self) {
        self.pending.clear();
        self.after_reply = false;
        self.phase = Phase::Idle;
    }

    pub(super) fn feed_claude(&mut self, line: &[u8], now: i64) {
        // An interrupted turn ends without a reply; matched on the raw bytes
        // and dropped, the text itself is never kept.
        if contains(line, b"[Request interrupted by user") {
            self.rest();
            return;
        }
        let Ok(entry) = serde_json::from_slice::<ClaudeLine>(line) else {
            return;
        };
        let items = match entry.message.as_ref().and_then(|m| m.content.as_ref()) {
            Some(ClaudeContent::Items(items)) => items.as_slice(),
            _ => &[],
        };
        match entry.kind.as_deref() {
            Some("user") => {
                let mut results = false;
                for item in items {
                    if item.kind.as_deref() == Some("tool_result") {
                        results = true;
                        if let Some(id) = &item.tool_use_id {
                            self.pending.remove(id);
                        }
                    }
                }
                if !results {
                    // A new prompt starts a fresh turn.
                    self.pending.clear();
                }
                self.after_reply = false;
                self.work();
            }
            Some("assistant") => {
                let stop = entry
                    .message
                    .as_ref()
                    .and_then(|m| m.stop_reason.as_deref());
                let mut calls = false;
                for item in items {
                    if item.kind.as_deref() == Some("tool_use") {
                        calls = true;
                        if let Some(id) = &item.id {
                            self.pending.insert(id.clone());
                        }
                    }
                }
                if stop == Some("end_turn") && !calls {
                    self.finish(now);
                } else {
                    self.after_reply = !calls && stop != Some("tool_use");
                    self.work();
                }
            }
            _ => {}
        }
    }

    pub(super) fn feed_codex(&mut self, line: &[u8], now: i64) {
        let Ok(entry) = serde_json::from_slice::<CodexLine>(line) else {
            return;
        };
        let Some(payload) = entry.payload else {
            return;
        };
        let kind = payload.kind.as_deref().unwrap_or("");
        match (entry.kind.as_deref(), kind) {
            (Some("event_msg"), "error") => {
                self.pending.clear();
                self.after_reply = false;
                self.phase = Phase::Error;
                self.done_at = now;
            }
            (Some("event_msg"), "task_started" | "user_message") => {
                self.pending.clear();
                self.after_reply = false;
                self.phase = Phase::Working;
            }
            (Some("event_msg"), "task_complete") => self.finish(now),
            (Some("event_msg"), "turn_aborted") => self.rest(),
            (Some("event_msg"), k) if k.ends_with("approval_request") => {
                self.phase = Phase::Approval;
            }
            (Some("event_msg"), "agent_message") => {
                if self.phase != Phase::Idle && self.phase != Phase::Done {
                    self.after_reply = true;
                    self.phase = Phase::Working;
                }
            }
            (Some("event_msg"), "token_count") => {}
            (Some("response_item"), k) if k.ends_with("call") => {
                if let Some(id) = payload.call_id {
                    self.pending.insert(id);
                }
                self.after_reply = false;
                if self.phase != Phase::Done {
                    self.phase = Phase::Working;
                }
            }
            (Some("response_item"), k) if k.ends_with("call_output") => {
                if let Some(id) = &payload.call_id {
                    self.pending.remove(id);
                }
                self.after_reply = false;
                if self.phase != Phase::Done {
                    self.phase = Phase::Working;
                }
            }
            _ => {}
        }
    }

    /// The log itself says the turn is over, in something written after `at`.
    /// Never from silence, and never for tools whose files are not read.
    pub(super) fn ended_after(&self, at: i64) -> bool {
        !self.provider.size_only()
            && matches!(self.phase, Phase::Idle | Phase::Done | Phase::Error)
            && self.last_write > at
    }

    /// Where the tool stands at `now`.
    pub fn state(&self, now: i64) -> State {
        let quiet = now - self.last_write;
        match self.phase {
            Phase::Idle => State::Idle,
            Phase::Done if now - self.done_at < DONE_HOLD_MS => State::Done,
            Phase::Done => State::Idle,
            Phase::Error if now - self.done_at < DONE_HOLD_MS => State::Error,
            Phase::Error => State::Idle,
            Phase::Approval if quiet < STALE_MS => State::Waiting,
            Phase::Approval => State::Idle,
            Phase::Working
                if self.provider.size_only()
                    && (CURSOR_PAUSE_MS..CURSOR_DONE_MS).contains(&quiet) =>
            {
                State::Waiting
            }
            Phase::Working if quiet >= STALE_MS => State::Idle,
            // Heuristic: a tool call left unanswered while the log is silent
            // is most likely blocked on the permission prompt.
            Phase::Working if !self.pending.is_empty() && quiet >= WAIT_AFTER_MS => State::Waiting,
            // Heuristic: a reply with no stop reason followed by a long
            // silence is the end of the turn.
            Phase::Working
                if self.after_reply && self.pending.is_empty() && quiet >= QUIET_DONE_MS =>
            {
                State::Done
            }
            Phase::Working => State::Working,
        }
    }
}

pub(super) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

// Only the fields the state machine needs; message text is IgnoredAny.
#[derive(Deserialize)]
pub(super) struct ClaudeLine {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) message: Option<ClaudeMessage>,
}

#[derive(Deserialize)]
pub(super) struct ClaudeMessage {
    pub(super) stop_reason: Option<String>,
    pub(super) content: Option<ClaudeContent>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum ClaudeContent {
    Items(Vec<ClaudeItem>),
    #[allow(dead_code)]
    Other(IgnoredAny),
}

#[derive(Deserialize)]
pub(super) struct ClaudeItem {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) id: Option<String>,
    pub(super) tool_use_id: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct CodexLine {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) payload: Option<CodexPayload>,
}

#[derive(Deserialize)]
pub(super) struct CodexPayload {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) call_id: Option<String>,
}
