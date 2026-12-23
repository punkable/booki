/* AI agents (Claude Code, Codex…). Rust watches their local session logs and
   sends only state changes. They never put the notch on screen or take its
   tab: the card lists who is at work when someone opens it. */
import { t, curLang } from "../i18n.js";

export const AGENT_NAMES = {
  claude: "Claude", codex: "Codex", cursor: "Cursor", opencode: "OpenCode", hermes: "Hermes",
  gemini: "Gemini", windsurf: "Windsurf", goose: "Goose", cline: "Cline", continue: "Continue", "claude-app": "Claude",
};
export const agentIcon = (provider) => ({ codex: "ai-openai" }[provider] || `ai-${provider}`);
const SHOWN = 3;
const RANK = { waiting: 0, error: 1, working: 2 };

const active = new Map(); // provider -> { state: "working" | "waiting" | "error", since }

export function clearAgents() { active.clear(); }
export const anyAgent = () => active.size > 0;

export function recordAgent({ provider, state, since } = {}) {
  if (!AGENT_NAMES[provider]) return;
  if (state in RANK) active.set(provider, { state, since: Number(since) || Date.now() });
  else active.delete(provider);
}

/** Who is at work, those waiting on you first. */
export function agentRows() {
  return [...active].map(([provider, agent]) => ({ provider, ...agent }))
    .sort((a, b) => RANK[a.state] - RANK[b.state] || a.since - b.since).slice(0, SHOWN);
}

export function agentLabel(state, provider) {
  const key = { working: "notch.agentWorking", waiting: "notch.agentPaused", error: "notch.agentError" }[state];
  return t(key).replace("{agent}", () => AGENT_NAMES[provider] || provider);
}

/** "3 min" / "1 h 5 min": how long it has been so. */
export function agentDuration(since, now = Date.now()) {
  const minutes = Math.max(0, Math.floor((now - Number(since || now)) / 60000));
  const unit = (value, name) => {
    try { return new Intl.NumberFormat(curLang(), { style: "unit", unit: name, unitDisplay: "short" }).format(value); } catch (_) { return `${value}`; }
  };
  if (minutes < 1) return `< ${unit(1, "minute")}`;
  if (minutes < 60) return unit(minutes, "minute");
  return `${unit(Math.floor(minutes / 60), "hour")} ${minutes % 60 ? unit(minutes % 60, "minute") : ""}`.trim();
}
