//! Booki used to put itself in the settings of other tools (Claude Code, Codex,
//! Gemini CLI, Cursor) to hear what they did. It does not any more: what it
//! left there is taken out once, and when it is uninstalled.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const STATUSLINE: &str = "--claude-statusline";
const HOOK: &str = "--agent-hook";
const CLEANUP: &str = "--agent-cleanup";

/// A session of theirs that began before the update still calls Booki: it is
/// answered with nothing, and never with a window.
pub(crate) fn run_cli() -> bool {
    let ours = |arg: &String| [STATUSLINE, HOOK, CLEANUP].contains(&arg.as_str());
    let Some(arg) = std::env::args().find(ours) else {
        return false;
    };
    if arg == CLEANUP {
        clean();
    }
    true
}

fn kept() -> Option<PathBuf> {
    dirs::data_local_dir().map(|folder| folder.join("Booki").join("agents"))
}

/// Once: afterwards there is nothing of it to look for.
pub(crate) fn once() {
    if cfg!(booki_alpha) {
        return;
    }
    crate::util::quietly(|| {
        let there = |folder: &PathBuf| folder.is_dir();
        if let Some(folder) = kept().filter(there) {
            clean();
            if let Err(error) = std::fs::remove_dir_all(&folder) {
                log::warn!("what other tools told of themselves is still there: {error}");
            }
        }
    });
}

fn clean() {
    if cfg!(booki_alpha) {
        return;
    }
    let home = dirs::home_dir();
    let own = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|text| !text.trim().is_empty())
    };
    let mut files: Vec<PathBuf> = Vec::new();
    let claude = own("CLAUDE_CONFIG_DIR").unwrap_or_default();
    files.extend(
        claude
            .split(',')
            .filter(|text| !text.trim().is_empty())
            .map(|text| Path::new(text.trim()).join("settings.json")),
    );
    files.extend(own("CODEX_HOME").map(|text| Path::new(&text).join("hooks.json")));
    if let Some(home) = home {
        files.extend([
            home.join(".claude/settings.json"),
            home.join(".config/claude/settings.json"),
            home.join(".codex/hooks.json"),
            home.join(".gemini/settings.json"),
            home.join(".cursor/hooks.json"),
        ]);
    }
    let line = kept().and_then(|folder| {
        let bytes = std::fs::read(folder.join("statusline-wrapped.json")).ok()?;
        let kept: Value = serde_json::from_slice(&bytes).ok()?;
        kept["command"].as_str().map(str::to_string)
    });
    for file in files {
        if let Err(error) = take_out(&file, line.as_deref()) {
            log::warn!("Agent settings cleanup failed: {error}");
        }
    }
}

/// A file that does not name Booki, or that cannot be understood, stays as it is.
fn take_out(file: &Path, line: Option<&str>) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Ok(());
    };
    if !text.contains(STATUSLINE) && !text.contains(HOOK) {
        return Ok(());
    }
    let mut all: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let settings = all.as_object_mut().ok_or("it is not a list of settings")?;
    without(settings, line);
    let bytes = serde_json::to_vec_pretty(&all).map_err(|error| error.to_string())?;
    crate::snapshot::write_bytes(file, &bytes)
}

/// Takes out only what is Booki's. `line` is the person's own status line, that
/// Booki had put its own around.
fn without(settings: &mut Map<String, Value>, line: Option<&str>) {
    let calls = |value: &Value, what: &str| {
        let command = value.get("command").and_then(Value::as_str);
        command.is_some_and(|command| command.contains(what))
    };
    if settings
        .get("statusLine")
        .is_some_and(|own| calls(own, STATUSLINE))
    {
        match line {
            Some(line) => settings["statusLine"]["command"] = json!(line),
            None => drop(settings.remove("statusLine")),
        }
    }
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    for groups in hooks.values_mut().filter_map(Value::as_array_mut) {
        groups.retain_mut(|group| {
            if calls(group, HOOK) {
                return false;
            }
            let Some(inside) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = inside.len();
            inside.retain(|one| !calls(one, HOOK));
            !inside.is_empty() || before == 0
        });
    }
    hooks.retain(|_, groups| groups.as_array().is_none_or(|all| !all.is_empty()));
    if hooks.is_empty() {
        settings.remove("hooks");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_bookis_is_taken_out() {
        let ours = "\"C:/Booki/booki-dock.exe\" --agent-hook claude";
        let mut all = json!({
            "model": "mine",
            "statusLine": { "type": "command", "command": "\"C:/Booki/booki-dock.exe\" --claude-statusline", "padding": 1 },
            "hooks": {
                "Stop": [
                    { "hooks": [{ "type": "command", "command": ours }] },
                    { "hooks": [{ "type": "command", "command": "bell" }, { "type": "command", "command": ours }] }
                ],
                "stop": [{ "command": ours }, { "command": "own" }],
                "PostToolUse": [{ "matcher": "*", "hooks": [{ "type": "command", "command": ours }] }]
            }
        });
        without(all.as_object_mut().unwrap(), Some("my-line --short"));
        assert_eq!(
            all,
            json!({
                "model": "mine",
                "statusLine": { "type": "command", "command": "my-line --short", "padding": 1 },
                "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "bell" }] }], "stop": [{ "command": "own" }] }
            })
        );
        let mut mine = json!({ "statusLine": { "command": "x --claude-statusline" }, "hooks": { "Stop": [{ "command": ours }] } });
        without(mine.as_object_mut().unwrap(), None);
        assert_eq!(mine, json!({}));
    }

    #[test]
    fn a_file_of_somebody_else_is_not_even_written() {
        let file = std::env::temp_dir().join(format!("booki-left-{}.json", std::process::id()));
        for text in ["{ \"a\" : 1 }", "not json --agent-hook"] {
            std::fs::write(&file, text).unwrap();
            let _ = take_out(&file, None);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
        std::fs::remove_file(file).unwrap();
    }
}
