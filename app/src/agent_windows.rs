//! Only verified desktop executables participate. A browser title, a project
//! name or an arbitrary terminal session is never evidence of an agent.
pub fn provider(exe: &str) -> Option<&'static str> {
    let file = exe.rsplit(['/', '\\']).next()?;
    [
        ("chatgpt.exe", "chatgpt"),
        ("claude.exe", "claude-app"),
        ("codex.exe", "codex"),
        ("opencode.exe", "opencode"),
        ("opencode desktop.exe", "opencode"),
        ("opencode-rust.exe", "opencode"),
        ("hermes.exe", "hermes"),
        ("hermes agent.exe", "hermes"),
        ("hermes-agent.exe", "hermes"),
        ("cursor.exe", "cursor"),
        ("windsurf.exe", "windsurf"),
    ]
    .into_iter()
    .find_map(|(name, id)| file.eq_ignore_ascii_case(name).then_some(id))
}

#[cfg(test)]
mod tests {
    use super::provider;
    #[test]
    fn recognizes_desktop_apps_without_title_matching() {
        assert_eq!(provider(r"C:\apps\Claude.EXE"), Some("claude-app"));
        assert_eq!(provider("apps/ChatGPT.exe"), Some("chatgpt"));
        assert_eq!(provider("C:/Claude.exe/chrome.exe"), None);
        assert_eq!(provider("opencode-helper.exe"), None);
        assert_eq!(provider("Hermes Agent.exe"), Some("hermes"));
    }
}
