import { dock, invoke, onAgentActivity } from "../api.js";
import { icon } from "../icons.js";
import { t } from "../i18n.js";
import { sessionRows } from "./sessions-model.js";

const names = { "claude-app": "Claude", chatgpt: "ChatGPT", claude: "Claude Code", codex: "Codex", cursor: "Cursor", hermes: "Hermes Agent", opencode: "OpenCode", windsurf: "Windsurf" };
const glyphs = { "claude-app": "ai-claude-app", claude: "ai-claude", chatgpt: "ai-openai", codex: "ai-openai", hermes: "ai-hermes", opencode: "ai-opencode" };
const states = { working: "notch.agentWorking", waiting: "notch.agentPaused", error: "notch.agentError", done: "notch.agentDone" };

export function mountSessions(section, style, close) {
  const list = document.createElement("div");
  list.className = "session-list";
  list.classList.toggle("session-private", !!style.privateActivity);
  section.append(list);
  let stopped = false, generation = 0, timer;
  const disposers = [];
  let previous;
  const refresh = async () => {
    const request = ++generation;
    const [windows, events, attention] = await Promise.all([
      invoke("agent_windows").catch(() => null),
      invoke("agent_activity").catch(() => null),
      dock.attentionWindows().catch(() => []),
    ]);
    if (stopped || request !== generation) return;
    const rows = sessionRows(windows, events, style.provider, attention);
    const fingerprint = JSON.stringify([rows, windows == null && events == null]);
    if (previous === fingerprint) return;
    previous = fingerprint;
    const focus = list.contains(document.activeElement) && document.activeElement.dataset.session;
    list.replaceChildren();
    if (!rows.length) list.textContent = t(windows == null && events == null ? "overhaul.failed" : "sessions.none");
    for (const row of rows) {
      const button = document.createElement(row.hwnd ? "button" : "div");
      button.className = "session-row";
      button.dataset.session = row.provider + "/" + row.hwnd;
      button.dataset.state = row.state;
      const mark = document.createElement("span");
      mark.innerHTML = icon(glyphs[row.provider] || "activity");
      const label = document.createElement("span");
      const name = names[row.provider] || row.provider;
      label.textContent = states[row.state] ? t(states[row.state]).replace("{agent}", name) : name;
      if (row.state === "attention") label.textContent += " · " + t("dock.attention");
      if (row.number) label.textContent += " · " + row.number;
      const status = document.createElement("span");
      status.className = "session-status";
      status.textContent = states[row.state] ? t(states[row.state]).replace("{agent}", "").trim()
        : t(row.state === "attention" ? "dock.attention" : "sessions.idle");
      if (row.number) status.textContent += " · " + row.number;
      button.append(mark, label, status);
      if (row.hwnd) {
        button.type = "button";
        button.title = t("sessions.return");
        const arrow = document.createElement("span");
        arrow.innerHTML = icon("external");
        button.append(arrow);
        button.onclick = async () => {
          const current = await invoke("agent_windows").catch(() => []);
          if (stopped) return;
          if (current?.some(([id, hwnd]) => id === row.provider && hwnd === row.hwnd) && await dock.focusWindow(row.hwnd).catch(() => false)) close();
          else {
            previous = null;
            await refresh();
            if (stopped) return;
            previous = null;
            const notice = document.createElement("div");
            notice.setAttribute("role", "status");
            notice.textContent = t("sessions.gone");
            list.prepend(notice);
          }
        };
      }
      list.append(button);
      if (button.dataset.session === focus) button.focus({ preventScroll: true });
    }
  };
  const schedule = () => { clearTimeout(timer); timer = setTimeout(refresh, 100); };
  for (const subscription of [onAgentActivity(schedule), dock.onSystemChange("attention", schedule)]) {
    subscription.then(fn => { if (stopped) fn(); else disposers.push(fn); }).catch(() => {});
  }
  const interval = setInterval(refresh, 6000);
  refresh();
  return { refresh, dispose() { stopped = true; disposers.forEach(fn => fn()); clearTimeout(timer); clearInterval(interval); } };
}
