/* Claude Code / Codex finishing or asking for approval while the dock is out:
   the notch is hidden then, so the dock shows the short notice itself. While
   the dock is tucked away the notch owns these (notch.js). One notice per
   change: the backend only emits on a state change, and repeats are dropped. */
import { invoke, onAgentActivity } from "../api.js";
import { t } from "../i18n.js";
import { S } from "./state.js";
import { fullscreenAlert } from "./autohide.js";
import { notify } from "./notices.js";

export const AGENT_NAMES = {
  chatgpt: "ChatGPT", hermes: "Hermes Agent", claude: "Claude", codex: "Codex", cursor: "Cursor", opencode: "OpenCode",
  gemini: "Gemini", windsurf: "Windsurf", goose: "Goose", cline: "Cline", continue: "Continue", "claude-app": "Claude",
};

const last = new Map();
onAgentActivity((activity) => {
  const { provider, state } = activity;
  const before = last.get(provider);
  last.set(provider, state);
  if (before === state || !["done", "waiting", "error"].includes(state)) return;
  if (S.fullscreen) {
    if (S.cfg?.notchAgents !== false && ["waiting", "error"].includes(state)) {
      fullscreenAlert("urgentAgents", t(state === "waiting" ? "notch.agentPaused" : "notch.agentError").replace("{agent}", () => AGENT_NAMES[provider] || provider));
    }
    return;
  }
  if (document.visibilityState !== "visible") return;
  const key = state === "done" ? "notch.agentDone" : state === "error" ? "notch.agentError" : "notch.agentPaused";
  notify(t(key).replace("{agent}", () => AGENT_NAMES[provider] || provider)).catch(() => {});
});

// A taskbar flash identifies one window even when an app has no local activity
// feed. Trigger only on newly flashing handles and recheck after the IPC.
let flashing = new Set();
export async function onAgentAttention(handles, initial = false) {
  const current = new Set(Array.isArray(handles) ? handles : []);
  const added = [...current].filter(hwnd => !flashing.has(hwnd));
  flashing = current;
  if (initial || !S.fullscreen || !added.length || S.cfg.notchAgents === false || S.cfg.notchLive?.urgentAgents === false) return;
  const windows = await invoke("agent_windows").catch(() => []);
  if (!Array.isArray(windows) || S.cfg.notchAgents === false) return;
  const match = windows.find(([, hwnd]) => added.includes(hwnd) && flashing.has(hwnd));
  if (match) fullscreenAlert("urgentAgents", (AGENT_NAMES[match[0]] || match[0]) + " · " + t("dock.attention"));
}
