/* AI assistants: what is left of each plan, and who is working. */
import { invoke, onAgentActivity } from "../../api.js";
import { curLang, t } from "../../i18n.js";
import { usageResets, usageSnapshot } from "../../usage-reset.js";
import { singleFlight } from "../async-cache.js";
import { findWidgetPin } from "../helpers.js";
import { notify, pictureBusy, quiet } from "../notices.js";
import { aiReading, tokenText, TONE_COLORS, usageTone } from "../readings.js";
import { S } from "../state.js";
import { setTileLabel } from "../tooltip.js";
import { setMetric, setText } from "../widget-view.js";
import { eachWidget, resetGlyph, setCornerGlyph, setWidgetAvailable, widgetPresent } from "./registry.js";
import { syncRotation } from "./rotation.js";

// AI usage of the tools found on this PC (Claude Code, Codex), read by the
// backend from their own local usage logs only: no sign-in, no network.
// Codex logs carry its plan's windows (used percentages); the card shows
// the remaining share. Claude's logs carry only token counts, so quota is
// explicitly unknown instead of displaying elapsed time as an allowance. Asked every five minutes,
// only while pinned.
const resetClock = (seconds) => seconds > 0
  ? new Date(seconds * 1000).toLocaleString(curLang(), { weekday: "short", hour: "numeric", minute: "2-digit" })
  : "";
const windowName = (label) => (label === "week" ? t("w.aiWeek") : label === "month" ? t("w.aiMonth") : label);
const resetsText = (seconds) => { const r = resetClock(seconds); return r ? ` · ${t("w.aiResets").replace("{time}", () => r)}` : ""; };
const tokensText = (n) => t("w.aiTokens").replace("{n}", () => tokenText(n));
/** Every hint line for one provider. */
function aiHintLines(p) {
  if (p.detected === false) return [`${p.name} · ${t("panelFlow.notDetected")}`];
  const week = `${p.name} · ${t("w.aiWeekTokens").replace("{n}", () => tokensText(p.week_tokens))}`;
  if ((p.windows || []).length) {
    return p.windows.map((w) => `${p.name} ${windowName(w.label)} · ${Math.round(w.percent)}%${resetsText(w.resets_at)}`);
  }
  if (p.block) {
    return [
      `${p.name} · ${t("w.aiBlock")}: ${tokensText(p.block.tokens)}${resetsText(p.block.resets_at)}`,
      `${p.name} · ${t("w.aiBlockElapsed").replace("{n}", () => Math.round(p.block.elapsed_percent))}`,
      week,
      `${p.name} · ${t("w.aiQuotaUnknown")}`,
    ];
  }
  return [`${p.name} · ${t("w.aiIdle")}`, `${p.name} · ${t("w.aiQuotaUnknown")}`, ...(p.week_tokens > 0 ? [week] : [])];
}
// Every active provider takes a turn on the card (about every 6 s);
// rotating repaints the cached reading, it never reads the logs again.
let aiTurn = 0;
export const canTurnAi = () => widgetPresent("ai") && (aiReading.last || []).length > 1;
export function turnAi() { aiTurn++; paintAi(aiReading.last); }
const aiStages = new Map();
let stageRevision = 0;
function updateStage({ provider, state }) {
  if (["working", "waiting", "error"].includes(state)) aiStages.set(provider, state);
  else aiStages.delete(provider);
}
onAgentActivity(event => {
  stageRevision++;
  updateStage(event);
  aiTurn = 0;
  paintAi(aiReading.last || []);
}).catch(() => {});
const PROVIDER_ICON = { "claude-app": "ai-claude-app", claude: "ai-claude", chatgpt: "ai-openai", codex: "ai-openai", hermes: "ai-hermes", cursor: "ai-cursor", opencode: "ai-opencode" };
function paintAi(providers) {
  eachWidget("ai", (el) => {
    const style = findWidgetPin(el.dataset.id)?.style || {};
    if (style.aiView === "activity" || style.aiView === "both") {
      const active = [...aiStages].filter(([id]) => !style.provider || id === style.provider || (id === "claude-app" && style.provider === "claude"));
      const urgent = active.filter(([, state]) => state !== "working");
      if (active.length || style.aiView === "activity" || !providers.some(p => p.detected !== false && (!style.provider || p.id === style.provider))) {
        const [id, state] = urgent[0] || active[0] || [];
        const name = style.privateActivity ? "" : ({ "claude-app": "Claude", chatgpt: "ChatGPT", opencode: "OpenCode", hermes: "Hermes Agent" }[id] || (id ? id[0].toUpperCase() + id.slice(1) : t("sessions.activity")));
        const label = state ? t(state === "waiting" ? "notch.agentPaused" : state === "error" ? "notch.agentError" : "notch.agentWorking").replace("{agent}", name) : t("sessions.idle");
        setWidgetAvailable(el, true);
        setCornerGlyph(el, PROVIDER_ICON[id] || "activity", "session-" + (id || "idle"));
        setText(el, label.trim(), String(active.length));
        el.classList.toggle("needs-attention", urgent.length > 0);
        setTileLabel(el, label);
        el.dataset.tone = urgent.length ? "low" : "good";
        return;
      }
    }
    const quota = (provider) => !style.quotaOnly || (provider.windows || []).length > 0;
    // "Only with quota" hides the rest without removing them: one that starts
    // reporting its plan appears again by itself.
    const available = (style.provider ? providers.filter((provider) => provider.id === style.provider) : providers.filter((provider) => provider.detected !== false)).filter(quota);
    const urgent = available.filter((provider) => ["waiting", "error"].includes(aiStages.get(provider.id)));
    const working = available.filter((provider) => aiStages.get(provider.id) === "working");
    const shown = urgent.length ? urgent : working.length ? working : available;
    setWidgetAvailable(el, shown.some((provider) => provider.detected !== false));
    const hint = available.flatMap(aiHintLines).concat(t("w.aiLocal")).join("\n");
    if (!shown.length) {
      resetGlyph(el, "ai");
      setText(el, t("w.ai"), "—");
      setTileLabel(el, !available.length ? t("w.aiNone") : hint);
      return;
    }
    const current = shown[(style.rotate === false ? 0 : aiTurn) % shown.length];
    if (el.dataset.aiCurrent && el.dataset.aiCurrent !== current.id) {
      el.classList.remove("w-turn"); void el.offsetWidth; el.classList.add("w-turn");
    }
    el.dataset.aiCurrent = current.id;
    el.style.setProperty("--ai-brand", ({ claude: "#d97757", cursor: "#c6ccd8", opencode: "#b3a1ff" })[current.id] || "#10a37f");
    setCornerGlyph(el, PROVIDER_ICON[current.id] || "sparkles", `ai-${current.id}`);
    setTileLabel(el, hint);
    let tone = "good";
    if ((current.windows || []).length) {
      const top = current.windows.reduce((a, b) => (b.percent > a.percent ? b : a));
      setMetric(el, `${current.name} · ${t("w.aiRemaining")}`, Math.round(100 - Math.min(100, Math.max(0, top.percent))), undefined, "%");
      tone = usageTone(top.percent);
    } else {
      // Local Claude logs have token counts, not the subscription allowance.
      // An elapsed-time ring must never masquerade as remaining quota.
      const recorded = current.block?.tokens || current.week_tokens || 0;
      setText(el, recorded > 0 ? `${current.name} · ${t("refine.estimate")}` : current.name, recorded > 0 ? `~${tokenText(recorded).replace(/\s+/g, "")}` : "?");
    }
    el.dataset.tone = tone;
    el.classList.toggle("needs-attention", available.some((p) => (p.windows || []).some((w) => w.percent >= 95)));
    if (el.dataset.autoAccent) el.style.setProperty("--w-accent", TONE_COLORS[tone]);
  });
}
let usageBefore = null;
const usageSeen = new Set();
try {
  const saved = JSON.parse(localStorage.getItem("booki.usageResets") || "null");
  if (saved && Date.now() - saved.at < 8 * 86400000 && saved.at <= Date.now()) {
    usageBefore = usageSnapshot(saved.providers);
    for (const key of Array.isArray(saved.seen) ? saved.seen.slice(-64) : []) if (typeof key === "string") usageSeen.add(key);
  }
} catch (_) { /* A missing/corrupt local snapshot starts quietly. */ }
const usageQueue = [];
let usageRetry = 0;
let usageFlushing = false;
async function flushUsage() {
  if (usageFlushing) return;
  if (S.cfg?.notchAgents === false) usageQueue.length = 0;
  if (!usageQueue.length) { if (usageRetry) { clearInterval(usageRetry); usageRetry = 0; } return; }
  usageFlushing = true;
  try {
  if (quiet() || await pictureBusy()) return;
  const ev = usageQueue.shift();
  if (usageRetry) { clearInterval(usageRetry); usageRetry = 0; }
  const title = t(ev.kind === "block" ? "notch.usageBlockEnded" : "notch.usageReady").replace("{agent}", () => ev.name);
  await notify(title, "", { kind: "ai" });
  if (usageQueue.length) usageRetry = setInterval(flushUsage, 6000);
  } finally { usageFlushing = false; }
}
function noteUsage(providers) {
  if (S.cfg?.notchAgents === false) { usageQueue.length = 0; return; }
  const now = Math.floor(Date.now() / 1000);
  for (const ev of usageBefore ? usageResets(usageBefore, providers, now) : []) {
    if (usageSeen.has(ev.key)) continue;
    usageSeen.add(ev.key);
    usageQueue.push(ev);
  }
  usageBefore = usageSnapshot(providers);
  while (usageSeen.size > 64) usageSeen.delete(usageSeen.values().next().value);
  try { localStorage.setItem("booki.usageResets", JSON.stringify({ at: Date.now(), providers: usageBefore, seen: [...usageSeen] })); } catch (_) { /* storage unavailable */ }
  if (usageQueue.length && !usageRetry) usageRetry = setInterval(flushUsage, 20000);
  flushUsage();
}
function followsUsage(pins = S.cfg?.pinned || []) {
  return S.cfg?.notchAgents !== false && pins.some((pin) => (pin.kind === "widget" && pin.widget === "ai" && pin.style?.aiView !== "activity") || followsUsage(pin.children || []));
}
export const pollAi = singleFlight(async () => {
  const revision = stageRevision;
  const stages = await invoke("agent_activity").catch(() => null);
  if (revision === stageRevision && Array.isArray(stages)) {
    aiStages.clear();
    stages.forEach(updateStage);
    paintAi(aiReading.last || []);
  }
  let needUsage = followsUsage();
  eachWidget("ai", el => {
    if (findWidgetPin(el.dataset.id)?.style?.aiView !== "activity") needUsage = true;
  });
  if (!needUsage) { paintAi([]); return; }
  let providers = [];
  try { providers = (await aiReading.fresh(300000)) || []; } catch (_) { return; }
  if (!Array.isArray(providers)) return;
  paintAi(providers); syncRotation(); noteUsage(providers);
});

// "Your limit is back" also arrives with the bar tucked away, for who follows
// it with the AI widget. Nobody else's session logs are read for it.
setInterval(() => { if (!S.displayOff && followsUsage()) pollAi(); }, 300000);
