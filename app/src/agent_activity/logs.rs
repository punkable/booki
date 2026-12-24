//! Where each agent keeps its sessions, and following the newest ones.
use super::*;

/// Follows the newest session file of one tool.
pub(super) struct Watch {
    pub(super) provider: Provider,
    pub(super) path: Option<PathBuf>,
    pub(super) offset: u64,
    pub(super) modified: Option<std::time::SystemTime>,
    pub(super) carry: Vec<u8>,
    pub(super) machine: Machine,
    pub(super) reported: State,
    pub(super) since: i64,
    /// What the tool itself says it is doing, when its records tell.
    pub(super) exact: Option<State>,
}

impl Watch {
    pub(super) fn new(provider: Provider) -> Self {
        Watch {
            provider,
            path: None,
            offset: 0,
            modified: None,
            carry: Vec::new(),
            machine: Machine::new(provider),
            reported: State::Idle,
            since: 0,
            exact: None,
        }
    }

    pub(super) fn roots(&self) -> Vec<PathBuf> {
        match self.provider {
            Provider::Claude => crate::ai_usage::claude_dirs()
                .into_iter()
                .map(|d| d.join("projects"))
                .collect(),
            Provider::Codex => crate::ai_usage::codex_homes()
                .into_iter()
                .map(|home| home.join("sessions"))
                .collect(),
            Provider::Cursor => cursor_roots(),
            // The database only. account.json, auth.json and mcp-auth.json
            // are never named here.
            Provider::OpenCode => crate::ai_usage::opencode_data_dirs()
                .into_iter()
                .flat_map(|base| [base.join("opencode.db"), base.join("opencode.db-wal")])
                .collect(),
            Provider::Gemini => dirs::home_dir()
                .map(|h| vec![h.join(".gemini").join("tmp")])
                .unwrap_or_default(),
            Provider::Windsurf => dirs::home_dir()
                .map(|h| vec![h.join(".codeium").join("windsurf")])
                .unwrap_or_default(),
            Provider::Goose => goose_roots(),
            Provider::Cline => cline_roots(),
            Provider::Continue => dirs::home_dir()
                .map(|h| vec![h.join(".continue").join("sessions")])
                .unwrap_or_default(),
            Provider::Hermes => hermes_homes()
                .into_iter()
                .flat_map(|home| [home.join("state.db"), home.join("state.db-wal")])
                .collect(),
            Provider::ClaudeApp => claude_app_logs(),
        }
    }

    /// Switches to the most recently written file, if it changed.
    pub(super) fn discover(&mut self, now: i64) {
        if matches!(
            self.provider,
            Provider::OpenCode | Provider::Hermes | Provider::ClaudeApp
        ) {
            self.discover_files(now);
            return;
        }
        if self.provider.size_only() {
            self.discover_sessions(now);
            return;
        }
        let mut files = Vec::new();
        for root in self.roots() {
            crate::ai_usage::collect_jsonl(&root, now / 1000 - STALE_MS / 1000, 0, &mut files);
        }
        let Some((newest, _)) = files.into_iter().max_by_key(|f| f.1) else {
            return;
        };
        if self.path.as_ref() == Some(&newest) {
            return;
        }
        self.path = Some(newest);
        self.seed(now);
    }

    /// OpenCode: pick the newer of the database and its wal. Switching files
    /// keeps the current turn and only adopts the new length.
    pub(super) fn discover_files(&mut self, now: i64) {
        let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
        for path in self.roots() {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map(|(_, t)| modified > *t).unwrap_or(true) {
                best = Some((path, modified));
            }
        }
        // Older releases write one folder per session under storage/message.
        // The folder's own timestamp moves when a message lands in it, so the
        // newest folder is watched by metadata, without listing its files.
        let legacy = (self.provider == Provider::OpenCode)
            .then(crate::ai_usage::opencode_data_dirs)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|base| newest_child_dir(&base.join("storage").join("message")))
            .max_by_key(|(_, modified)| *modified);
        if let Some((path, modified)) = legacy {
            if best
                .as_ref()
                .is_none_or(|(_, previous)| modified > *previous)
            {
                best = Some((path, modified));
            }
        }
        let Some((newest, _)) = best else {
            return;
        };
        if self.path.as_ref() == Some(&newest) {
            return;
        }
        let switching = self.path.is_some();
        let len = std::fs::metadata(&newest).map(|m| m.len()).unwrap_or(0);
        self.path = Some(newest);
        if switching {
            self.offset = len;
            self.modified = std::fs::metadata(self.path.as_ref().unwrap())
                .ok()
                .and_then(|meta| meta.modified().ok());
            // The database folding its log into itself also moves here.
            return;
        }
        self.seed(now);
    }

    /// Gemini, Windsurf, Goose, Cline, Continue: the newest session file.
    /// Switching sessions starts a fresh size watch and does not read bytes.
    pub(super) fn discover_sessions(&mut self, now: i64) {
        let Some((newest, _)) = newest_session(&self.roots()) else {
            return;
        };
        if self.path.as_ref() == Some(&newest) {
            return;
        }
        self.path = Some(newest);
        self.seed(now);
    }

    /// Learns where a newly found file stands from its tail.
    pub(super) fn seed(&mut self, now: i64) {
        self.machine = Machine::new(self.provider);
        self.carry.clear();
        self.offset = 0;
        if self.provider.size_only() {
            // Remember current metadata and ignore everything already written.
            let metadata = self
                .path
                .as_ref()
                .and_then(|path| std::fs::metadata(path).ok());
            self.offset = metadata.as_ref().map_or(0, |meta| meta.len());
            self.modified = metadata.and_then(|meta| meta.modified().ok());
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            return;
        };
        let written = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(now, |d| d.as_millis() as i64);
        let len = meta.len();
        let (mut bytes, cut) = if crate::zst::is(&path) {
            (crate::zst::tail(&path, SEED_BYTES as usize), true)
        } else {
            let start = len.saturating_sub(SEED_BYTES);
            (read_range(&path, start, len - start), start > 0)
        };
        if cut && bytes.len() as u64 >= SEED_BYTES {
            // Drop the partial first line.
            match bytes.iter().position(|b| *b == b'\n') {
                Some(i) => {
                    bytes.drain(..=i);
                }
                None => bytes.clear(),
            }
        }
        self.offset = len;
        self.consume(bytes, written);
        // A turn that finished before we looked is old news.
        if self.machine.phase == Phase::Done {
            self.machine.rest();
        }
    }

    /// Reads what was appended since the last poll.
    pub(super) fn poll(&mut self, now: i64) {
        if self.provider.size_only() {
            self.poll_size(now);
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            return;
        };
        let len = meta.len();
        if len < self.offset {
            // Truncated or replaced: start over from its tail.
            self.seed(now);
            return;
        }
        if len == self.offset {
            return;
        }
        let take = (len - self.offset).min(MAX_READ);
        let bytes = read_range(&path, self.offset, take);
        if crate::zst::is(&path) {
            // Only whole frames; the one being written is read when it ends.
            let (text, end) = crate::zst::frames(&bytes);
            self.offset += end as u64;
            if end > 0 {
                self.consume(text, now);
            } else if take == MAX_READ {
                // Too much for one look and not a whole frame in it: go on
                // from the end instead of reading it again and again.
                self.offset = len;
            }
            return;
        }
        self.offset += bytes.len() as u64;
        self.consume(bytes, now);
    }

    /// Metadata-only providers: compare length and modification time. Never open it.
    pub(super) fn poll_size(&mut self, now: i64) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            return;
        };
        let len = meta.len();
        let modified = meta.modified().ok();
        // SQLite/WAL and older JSON storage can be rewritten in place. A
        // changed timestamp is activity even when the byte length is equal.
        let changed = len != self.offset
            || modified.is_some_and(|time| self.modified.is_some_and(|previous| time > previous));
        self.offset = len;
        self.modified = modified;
        if changed {
            self.machine.note_growth(now);
        } else if now - self.machine.last_write >= RUN_QUIET_MS {
            self.machine.rest();
        }
        // Asked again while something moves; at rest a glance at the file is
        // enough.
        if self.provider == Provider::OpenCode && (changed || self.reported != State::Idle) {
            self.exact =
                crate::opencode::turn(&crate::ai_usage::opencode_data_dirs(), now).map(|turn| {
                    match turn {
                        crate::opencode::Turn::Idle => State::Idle,
                        crate::opencode::Turn::Working => State::Working,
                        crate::opencode::Turn::Done => State::Done,
                        crate::opencode::Turn::Failed => State::Error,
                    }
                });
        }
    }

    pub(super) fn consume(&mut self, bytes: Vec<u8>, at: i64) {
        self.carry.extend_from_slice(&bytes);
        let Some(last) = self.carry.iter().rposition(|b| *b == b'\n') else {
            if !bytes.is_empty() {
                self.machine.last_write = self.machine.last_write.max(at);
            }
            return;
        };
        let complete: Vec<u8> = self.carry.drain(..=last).collect();
        for line in complete.split(|b| *b == b'\n') {
            if !line.is_empty() {
                self.machine.feed(line, at);
            }
        }
    }

    /// The new state when it changed, to be announced.
    pub(super) fn change(&mut self, now: i64) -> Option<Activity> {
        let mut state = self.exact.unwrap_or_else(|| self.machine.state(now));
        // The agent's own hooks, when installed, say exactly what it is doing,
        // except that a turn was interrupted: only its log tells.
        let hooked = crate::agent_bridge::hook_state(self.provider.id(), now)
            .filter(|h| !self.machine.ended_after(h.at * 1000));
        if let Some(hooked) = hooked {
            state = match hooked.state {
                "working" => State::Working,
                "waiting" => State::Waiting,
                "done" => State::Done,
                "error" => State::Error,
                _ => State::Idle,
            };
        }
        // "Done" only follows real work we saw.
        if state == State::Done
            && !matches!(self.reported, State::Working | State::Waiting | State::Done)
        {
            state = State::Idle;
        }
        if state == self.reported {
            return None;
        }
        self.reported = state;
        self.since = now;
        Some(self.activity())
    }

    pub(super) fn activity(&self) -> Activity {
        Activity {
            provider: self.provider.id(),
            state: self.reported.id(),
            since: self.since,
        }
    }

    pub(super) fn reset(&mut self) -> Option<Activity> {
        let was = self.reported;
        *self = Watch::new(self.provider);
        (was != State::Idle).then(|| self.activity())
    }

    pub(super) fn has_file(&self) -> bool {
        self.path.is_some()
    }
}

/// Where Hermes Agent keeps its database: its own variable, or the usual homes.
fn hermes_homes() -> Vec<PathBuf> {
    std::env::var_os("HERMES_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain(dirs::home_dir().map(|home| home.join(".hermes")))
        .chain(dirs::data_local_dir().map(|data| data.join("hermes")))
        .collect()
}

/// The Claude app's claude.ai IndexedDB write-ahead logs (`*.log`). LevelDB
/// rotates them, so every current one is a candidate; Local Storage and the
/// blobs beside them are left alone.
pub(super) fn claude_app_logs() -> Vec<PathBuf> {
    let Some(dir) = dirs::config_dir().map(|c| {
        c.join("Claude")
            .join("IndexedDB")
            .join("https_claude.ai_0.indexeddb.leveldb")
    }) else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "log"))
        .collect()
}

pub(super) fn goose_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(
            home.join(".local")
                .join("share")
                .join("goose")
                .join("sessions"),
        );
    }
    if let Some(config) = dirs::config_dir() {
        roots.push(config.join("goose").join("sessions"));
    }
    roots
}

// Cursor editor transcripts can be plain text; terminal snapshots and MCP
// tool catalogs in the neighboring project folders are not agent activity.
pub(super) fn cursor_project_roots(projects: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(projects) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path().join("agent-transcripts"))
        .filter(|path| path.is_dir())
        .collect()
}

pub(super) fn cursor_roots() -> Vec<PathBuf> {
    crate::ai_usage::cursor_data_dirs()
        .into_iter()
        .flat_map(|base| {
            let mut roots = cursor_project_roots(&base.join("projects"));
            roots.push(base.join("chats"));
            roots
        })
        .collect()
}

pub(super) fn cline_roots() -> Vec<PathBuf> {
    let Some(config) = dirs::config_dir() else {
        return Vec::new();
    };
    ["Code", "Cursor", "Windsurf", "Code - Insiders", "VSCodium"]
        .into_iter()
        .map(|app| {
            config
                .join(app)
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")
                .join("tasks")
        })
        .collect()
}

/// Names that hold credentials or settings, not a turn. Matched on the file
/// or directory name only; the bytes are never read.
pub(super) fn sensitive_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "auth",
        "account",
        "credential",
        "secret",
        "token",
        "cookie",
        "password",
        "mcp-auth",
        "settings",
        "config",
        "keychain",
        ".env",
    ]
    .iter()
    .any(|part| n.contains(part))
}

pub(super) fn skip_session_dir(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    sensitive_name(&n)
        || n.contains("cache")
        || n.contains("crashpad")
        || n.contains("blob_storage")
        || n.contains("indexeddb")
        || matches!(
            n.as_str(),
            "node_modules"
                | "logs"
                | "extensions"
                | "local storage"
                | "session storage"
                | "shared proto db"
                | "gpu"
        )
}

pub(super) const SESSION_WALK_CAP: u32 = 400;

pub(super) const SESSION_DEPTH: usize = 6;

/// The most recently modified direct subfolder, capped like the session walk.
pub(super) fn newest_child_dir(dir: &std::path::Path) -> Option<(PathBuf, std::time::SystemTime)> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .take(SESSION_WALK_CAP as usize * 10)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?.modified().ok()?)))
        .max_by_key(|(_, modified)| *modified)
}

pub(super) fn newest_session(roots: &[PathBuf]) -> Option<(PathBuf, std::time::SystemTime)> {
    let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
    let mut seen = 0u32;
    for root in roots {
        walk_sessions(root, 0, &mut best, &mut seen);
        if seen >= SESSION_WALK_CAP {
            break;
        }
    }
    best
}

pub(super) fn walk_sessions(
    dir: &std::path::Path,
    depth: usize,
    best: &mut Option<(PathBuf, std::time::SystemTime)>,
    seen: &mut u32,
) {
    if depth > SESSION_DEPTH || *seen >= SESSION_WALK_CAP {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        if *seen >= SESSION_WALK_CAP {
            return;
        }
        *seen += 1;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !skip_session_dir(&name) {
                walk_sessions(&entry.path(), depth + 1, best, seen);
            }
            continue;
        }
        if !kind.is_file() || sensitive_name(&name) || !session_extension(&entry.path()) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().map(|(_, t)| modified > *t).unwrap_or(true) {
            *best = Some((entry.path(), modified));
        }
    }
}

pub(super) fn session_extension(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("json") | Some("jsonl") | Some("txt") | Some("db") | Some("sqlite")
    )
}

pub(super) fn read_range(path: &PathBuf, start: u64, len: u64) -> Vec<u8> {
    let mut out = Vec::new();
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(start)).is_ok() {
            let _ = file.take(len).read_to_end(&mut out);
        }
    }
    out
}
