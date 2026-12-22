//! Adding Booki's entries to each agent's own settings, and taking them out.
use super::*;

pub(super) fn own_command(args: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    // Forward slashes work in cmd and in the Git Bash these agents use.
    let exe = exe.to_string_lossy().replace('\\', "/");
    Some(format!("\"{exe}\" {args}"))
}

pub(super) fn is_ours(command: &str, arg: &str) -> bool {
    command.contains(arg)
}

/// Every command string in an agent's hooks section.
pub(super) fn hook_commands(agent: Agent, doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for groups in doc
        .get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|h| h.values())
    {
        for entry in groups.as_array().into_iter().flatten() {
            if agent == Agent::Cursor {
                if let Some(c) = entry.get("command").and_then(Value::as_str) {
                    out.push(c.to_owned());
                }
            } else {
                for h in entry
                    .get("hooks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(c) = h.get("command").and_then(Value::as_str) {
                        out.push(c.to_owned());
                    }
                }
            }
        }
    }
    out
}

pub fn hooks_present(agent: Agent, doc: &Value) -> bool {
    hook_commands(agent, doc)
        .iter()
        .any(|c| is_ours(c, HOOK_ARG))
}

pub fn statusline_present(doc: &Value) -> bool {
    doc.pointer("/statusLine/command")
        .and_then(Value::as_str)
        .is_some_and(|c| is_ours(c, STATUSLINE_ARG))
}

/// Adds or removes Booki's status line in Claude's settings. The user's
/// own command is remembered in `wrapped` and restored on removal.
pub fn apply_statusline(
    settings: &mut Map<String, Value>,
    on: bool,
    ours: &str,
    wrapped: &mut Option<String>,
) {
    let current = settings
        .get("statusLine")
        .and_then(|s| s.get("command"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let already = current
        .as_deref()
        .is_some_and(|c| is_ours(c, STATUSLINE_ARG));
    if on && !already {
        *wrapped = current;
        let mut line = settings
            .get("statusLine")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        line.insert("type".into(), json!("command"));
        line.insert("command".into(), json!(ours));
        settings.insert("statusLine".into(), Value::Object(line));
    } else if !on && already {
        match wrapped.take() {
            Some(command) => {
                if let Some(line) = settings
                    .get_mut("statusLine")
                    .and_then(Value::as_object_mut)
                {
                    line.insert("command".into(), json!(command));
                }
            }
            None => {
                settings.remove("statusLine");
            }
        }
    }
}

/// Adds or removes Booki's hook entries, leaving every other hook alone.
pub fn apply_hooks(agent: Agent, settings: &mut Map<String, Value>, on: bool, ours: &str) {
    if agent == Agent::Cursor && on {
        settings.entry("version").or_insert(json!(1));
    }
    let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
    let Some(hooks) = hooks.as_object_mut() else {
        return;
    };
    let mine = |v: &Value| {
        v.get("command")
            .and_then(Value::as_str)
            .is_some_and(|c| is_ours(c, HOOK_ARG))
    };
    for event in agent.events() {
        let list = hooks.entry(*event).or_insert_with(|| json!([]));
        let Some(groups) = list.as_array_mut() else {
            continue;
        };
        // Drop ours first, so turning it on twice never duplicates it.
        if agent == Agent::Cursor {
            groups.retain(|entry| !mine(entry));
        } else {
            for group in groups.iter_mut() {
                if let Some(inner) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                    inner.retain(|h| !mine(h));
                }
            }
            groups.retain(|g| {
                g.get("hooks")
                    .and_then(Value::as_array)
                    .map_or(true, |inner| !inner.is_empty())
            });
        }
        if on {
            groups.push(agent.entry(event, ours));
        }
    }
    hooks.retain(|_, v| v.as_array().map_or(true, |a| !a.is_empty()));
    if hooks.is_empty() {
        settings.remove("hooks");
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct AgentStatus {
    pub id: &'static str,
    /// The agent's folder exists on this PC.
    pub available: bool,
    pub hooks: bool,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct BridgeStatus {
    /// Booki's Claude Code status line is installed.
    pub statusline: bool,
    /// When Claude Code last ran Booki as its status line (Unix seconds).
    pub statusline_seen: Option<i64>,
    /// Whether that call carried the plan usage.
    pub statusline_limits: bool,
    pub agents: Vec<AgentStatus>,
}

pub fn status() -> BridgeStatus {
    let doc = |a: Agent| {
        a.config_path()
            .and_then(|p| read_json(&p))
            .unwrap_or_else(|| json!({}))
    };
    let seen = dir().and_then(|d| read_json(&d.join("statusline-seen.json")));
    BridgeStatus {
        statusline_seen: seen
            .as_ref()
            .and_then(|v| v.get("at"))
            .and_then(Value::as_i64),
        statusline_limits: seen
            .as_ref()
            .and_then(|v| v.get("limits"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        statusline: statusline_present(&doc(Agent::Claude)),
        agents: AGENTS
            .into_iter()
            .map(|a| AgentStatus {
                id: a.id(),
                available: a.home().is_some(),
                hooks: hooks_present(a, &doc(a)),
            })
            .collect(),
    }
}

/// Reads an agent's config, lets `change` edit it, backs the original up
/// once and writes it back.
pub(super) fn edit_config(
    agent: Agent,
    change: impl FnOnce(&mut Map<String, Value>) -> Result<(), String>,
) -> Result<(), String> {
    let path = agent.config_path().ok_or("not installed")?;
    let original = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(err.to_string()),
    };
    let mut doc = match &original {
        Some(bytes) if !bytes.iter().all(u8::is_ascii_whitespace) => {
            serde_json::from_slice::<Value>(bytes).map_err(|_| {
                format!(
                    "{} is not valid JSON; it was left untouched",
                    path.display()
                )
            })?
        }
        _ => json!({}),
    };
    let map = doc
        .as_object_mut()
        .ok_or("the config file is not a JSON object")?;
    change(map)?;
    if let Some(bytes) = &original {
        let backup = path.with_extension("json.booki-backup");
        if !backup.exists() {
            std::fs::write(&backup, bytes).map_err(|e| e.to_string())?;
        }
    }
    write_atomic(&path, &doc).map_err(|e| e.to_string())
}

/// Turns Booki's Claude Code status line on or off.
pub fn set_statusline(on: bool) -> Result<BridgeStatus, String> {
    let wrapped_path = dir()
        .ok_or("no local data folder")?
        .join("statusline-wrapped.json");
    let mut wrapped = read_json(&wrapped_path)
        .and_then(|v| v.get("command").and_then(Value::as_str).map(str::to_owned));
    let ours = own_command(STATUSLINE_ARG).ok_or("no executable path")?;
    edit_config(Agent::Claude, |map| {
        apply_statusline(map, on, &ours, &mut wrapped);
        Ok(())
    })?;
    match wrapped {
        Some(command) => write_atomic(&wrapped_path, &json!({ "command": command })),
        None => match std::fs::remove_file(&wrapped_path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
    .map_err(|e| e.to_string())?;
    if !on {
        if let Some(d) = dir() {
            let _ = std::fs::remove_file(d.join("limits.json"));
        }
    }
    Ok(status())
}

/// Turns Booki's hooks on or off for one agent.
pub fn set_hooks(agent_id: &str, on: bool) -> Result<BridgeStatus, String> {
    let agent = Agent::from_id(agent_id).ok_or("unknown agent")?;
    let ours = own_command(&format!("{HOOK_ARG} {}", agent.id())).ok_or("no executable path")?;
    edit_config(agent, |map| {
        apply_hooks(agent, map, on, &ours);
        Ok(())
    })?;
    INSTALLED[AGENTS.iter().position(|a| *a == agent).unwrap_or(0)]
        .store(0, std::sync::atomic::Ordering::Relaxed);
    Ok(status())
}

/// Take Booki out of every agent's config, giving the user's own status line
/// back. A file that never mentions Booki is not rewritten.
pub(super) fn cleanup() {
    let mentions = |agent: Agent, arg: &str| {
        agent
            .config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .is_some_and(|text| text.contains(arg))
    };
    if mentions(Agent::Claude, STATUSLINE_ARG) {
        let _ = set_statusline(false);
    }
    for agent in AGENTS {
        if mentions(agent, HOOK_ARG) {
            let _ = set_hooks(agent.id(), false);
        }
    }
}
