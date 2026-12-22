/* AI agents (Claude Code, Codex…). Rust watches their local session logs and
   sends only state changes. Waiting for approval stays until answered; working
   stays quietly; a finished turn is a short notice, several one by one. */
import { t, curLang } from "../i18n.js";

export const AGENT_NAMES = {
  claude: "Claude", codex: "Codex", cursor: "Cursor", opencode: "OpenCode",
  gemini: "Gemini", windsurf: "Windsurf", goose: "Goose", cline: "Cline", continue: "Continue", "claude-app": "Claude",
};
export const agentIcon = (provider) => ({ codex: "ai-openai" }[provider] || `ai-${provider}`);
const DONE_MS = 5000;

const active = new Map(); // provider -> { state: "working" | "waiting" | "error", since }
let done = null; // { provider, since, until }
const doneQueue = [];

export function clearAgents() {
  active.clear();
  done = null;
  doneQueue.length = 0;
}
export const anyAgent = () => active.size > 0;

/** Take a state change. Returns the state when it is news worth a notice. */
export function recordAgent({ provider, state, since } = {}) {
  if (!AGENT_NAMES[provider]) return null;
  const before = active.get(provider)?.state;
  if (["working", "waiting", "error"].includes(state)) {
    active.set(provider, { state, since: Number(since) || Date.now() });
    return state !== "working" && state !== before ? state : null;
  }
  active.delete(provider);
  if (state !== "done" || done?.provider === provider || doneQueue.some((row) => row.provider === provider)) return null;
  doneQueue.push({ provider, since: Number(since) || Date.now() });
  return "done";
}
/** An agent that had already finished when the notch started is not news. */
export function dropFinished() { doneQueue.length = 0; }

/** The agent to show now; several take turns, those waiting on you first. */
export function currentAgent(now, turnMs) {
  const all = [...active].map(([provider, agent]) => ({ provider, ...agent }));
  const urgent = all.filter((agent) => agent.state !== "working");
  const eligible = urgent.length ? urgent : all;
  return eligible.length ? eligible[Math.floor(now / turnMs) % eligible.length] : null;
}
export function finishedAgent(now) {
  if (done && done.until > now) return done;
  const next = doneQueue.shift();
  done = next ? { ...next, until: now + DONE_MS } : null;
  return done;
}

export function agentLabel(state, provider) {
  const key = { working: "notch.agentWorking", waiting: "notch.agentPaused", done: "notch.agentDone", error: "notch.agentError" }[state];
  return t(key).replace("{agent}", () => AGENT_NAMES[provider] || provider);
}

/** "3 min" / "1 h 5 min": how long a turn has been running. */
export function agentDuration(since, now = Date.now()) {
  const minutes = Math.max(0, Math.floor((now - Number(since || now)) / 60000));
  const unit = (value, name) => {
    try { return new Intl.NumberFormat(curLang(), { style: "unit", unit: name, unitDisplay: "short" }).format(value); } catch (_) { return `${value}`; }
  };
  if (minutes < 1) return `< ${unit(1, "minute")}`;
  if (minutes < 60) return unit(minutes, "minute");
  return `${unit(Math.floor(minutes / 60), "hour")} ${minutes % 60 ? unit(minutes % 60, "minute") : ""}`.trim();
}

/** "hace 2 min" / "2 min ago", in the notch's language. */
export function agentElapsed(since, now = Date.now()) {
  const seconds = Math.max(0, Math.round((now - Number(since || now)) / 1000));
  let rtf;
  try { rtf = new Intl.RelativeTimeFormat(curLang(), { numeric: "auto", style: "short" }); } catch (_) { return ""; }
  if (seconds < 60) return rtf.format(-seconds, "second");
  if (seconds < 3600) return rtf.format(-Math.floor(seconds / 60), "minute");
  return rtf.format(-Math.floor(seconds / 3600), "hour");
}
