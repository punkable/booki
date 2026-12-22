/* The one thing worth a glance on the tab, and how each kind looks.

   `currentActivity` picks it, most urgent first. `LOOKS` says how a kind is
   shown: `show` names the parts of the tab it uses (styles/notch.css), and
   `card` fills the hover card. A new kind is one entry here and one line in
   `idleActivity`. */
import { icon } from "../icons.js";
import { invoke } from "../api.js";
import { t, curLang } from "../i18n.js";
import { mediaPosition } from "../live-state.js";
import { clockParts, MEDIA_SVG } from "../dock/widget-view.js";
import { N, body, pill, hasRecentMedia } from "./state.js";
import { AGENT_NAMES, agentDuration, agentElapsed, agentIcon, agentLabel, anyAgent, currentAgent, finishedAgent } from "./agents.js";
import { nudgePresence, yieldsScreen } from "./presence.js";
import { paintCard } from "./card.js";

/** Things that go on for a while take turns at this pace. */
const TURN_MS = 6000;
const FOCUS_DONE_MS = 60000;
const MEDIA_PEEK_MS = 5000;

// Where the notch hides, only what needs you now gets through.
const URGENT = new Set(["volume", "agent-waiting", "agent-error", "agent-done", "charging", "done", "battery", "capture"]);

export function currentActivity(now = Date.now()) {
  // Over a video or a game the notch stays a dot; the card still works.
  if ((N.watching || N.scene === "game") && !N.cardOpen) return null;
  const activity = idleActivity(now);
  if (activity && yieldsScreen() && N.scene !== "code") {
    if (!URGENT.has(activity.kind) || (activity.kind === "battery" && activity.level > 10)) return null;
  }
  return activity;
}

const alive = (flash, now) => (flash && flash.until > now ? flash : null);

function idleActivity(now) {
  const { live } = N;
  const flash = live.volume && alive(N.volumeFlash, now);
  if (flash) return { kind: "volume", ...flash };
  const agent = N.agentsOn ? currentAgent(now, TURN_MS) : null;
  if (agent && agent.state !== "working") return { ...agent, kind: `agent-${agent.state}` };
  const finished = N.agentsOn ? finishedAgent(now) : null;
  if (finished) return { ...finished, kind: "agent-done" };
  const plugged = live.battery && alive(N.chargeFlash, now);
  if (plugged) return { kind: "charging", ...plugged };
  const captured = live.capture !== false && alive(N.captureFlash, now);
  if (captured) return { kind: "capture", ...captured };
  // A nearly flat battery outranks the music; a merely low one waits behind it.
  const charge = live.battery && N.battery && !N.battery.charging ? N.battery.level : 101;
  if (charge <= 10) return { kind: "battery", level: charge };
  // Music introduces itself for a few seconds, then waits in the card.
  if (live.media && N.media?.playing && (N.musicWhilePlaying || N.mediaPeekUntil > now)) {
    return { kind: "media", until: N.musicWhilePlaying ? now + MEDIA_PEEK_MS : N.mediaPeekUntil };
  }
  const ongoing = [timerActivity(now), downloadActivity(now), agent && { ...agent, kind: "agent" }].filter(Boolean);
  if (ongoing.length) return ongoing[N.cardOpen ? 0 : Math.floor(now / TURN_MS) % ongoing.length];
  const ended = live.timer && N.focusTimers.find((style) => Number(style.endsAt) <= now && now - Number(style.endsAt) < FOCUS_DONE_MS);
  if (ended) {
    const next = (Array.isArray(ended.tasks) ? ended.tasks : []).find((task) => !task.done)?.text || "";
    return { kind: "done", next, until: Number(ended.endsAt) + FOCUS_DONE_MS };
  }
  if (charge <= 15) return { kind: "battery", level: charge };
  if (N.tray.length && live.tray !== false) return { kind: "tray", count: N.tray.length };
  return null;
}

function timerActivity(now) {
  const timer = N.live.timer && N.focusTimers.find((style) => Number(style.endsAt) > now);
  if (!timer) return null;
  const total = Math.min(180, Math.max(1, Number(timer.minutes) || 25)) * 60;
  const left = Math.max(0, Math.ceil((Number(timer.endsAt) - now) / 1000));
  return { kind: "timer", left, progress: Math.min(1, left / total) };
}

function downloadActivity(now) {
  const { download } = N;
  if (!download || N.live.download === false || (download.until && download.until <= now)) return null;
  return { ...download, kind: "download" };
}

/** Rust says how a download goes; the last word stays for a moment. */
export function recordDownload({ id, state, percent, title } = {}) {
  if (state === "start" || state === "progress") {
    const known = Number(percent) >= 0;
    N.download = { id, state: "running", percent: known ? Math.min(99, Math.round(Number(percent))) : null, title: title || (N.download?.id === id ? N.download.title : "") };
  } else if (N.download?.id === id) {
    // Finishing has its own notice, with the file's buttons.
    N.download = state === "error" ? { ...N.download, state: "error", until: Date.now() + 4000 } : null;
  }
  repaint();
}

const mmss = (seconds) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
const captureNames = ({ microphone = [], camera = [] } = {}) => [...new Set([...camera, ...microphone])].join(", ");
const captureLabel = ({ microphone = [], camera = [] } = {}) => t(camera.length ? (microphone.length ? "notch.captureBoth" : "notch.captureCamera") : "notch.captureMic");
const captureIcon = ({ camera = [] } = {}) => (camera.length ? "camera" : "mic");

const agentLook = (state) => ({
  show: "mark state",
  text: (a) => AGENT_NAMES[a.provider] || a.provider,
  mark: (a) => agentIcon(a.provider),
  state: `agent-${state}`,
  label: (a) => agentLabel(state, a.provider),
  card: (a) => {
    const song = state === "working" && hasRecentMedia();
    // Working shows how long the turn has run; the others, when they began.
    return { title: agentLabel(state, a.provider), sub: song ? N.media.title || N.media.artist : (state === "working" ? agentDuration : agentElapsed)(a.since), mark: agentIcon(a.provider), button: song ? playButton() : null };
  },
});

const LOOKS = {
  volume: { show: "ring text", text: (a) => (a.muted ? t("notch.muted") : `${a.level}%`), ring: (a) => (a.muted ? 0 : a.level / 100), card: (a) => ({ big: true, title: a.muted ? t("notch.muted") : `${a.level}%`, sub: t("w.volume"), bar: [a.muted ? 0 : a.level / 100, "volume"] }) },
  timer: { show: "ring text", text: (a) => mmss(a.left), ring: (a) => a.progress, tick: 1000, card: (a) => ({ big: true, title: mmss(a.left), sub: t("w.focus"), bar: [a.progress, "focus"] }) },
  done: { show: "dot text", text: () => t("notch.focusDone"), card: (a) => ({ big: true, title: t("focus.finished"), sub: a.next ? t("notch.nextTask").replace("{task}", () => a.next) : t("notch.takeBreak") }) },
  battery: { show: "dot text", text: (a) => `${a.level}%`, card: (a) => ({ big: true, title: `${a.level}%`, sub: t("notch.batteryLow"), bar: [a.level / 100, "low"] }) },
  charging: { show: "dot text", text: (a) => `${a.level}%`, card: (a) => ({ big: true, title: `${a.level}%`, sub: t("notch.charging"), bar: [a.level / 100, "charging"] }) },
  media: { show: "art eq", card: () => songCard() },
  download: {
    show: "ring text",
    text: (a) => (a.state === "error" ? t("dl.failed") : a.percent == null ? "…" : `${a.percent}%`),
    ring: (a) => (a.percent ?? 0) / 100,
    busy: (a) => a.state === "running" && a.percent == null,
    label: (a) => `${a.title || t("w.collector")}. ${a.percent == null ? "" : `${a.percent}%`}`,
    card: (a) => ({ title: a.title || t("w.collector"), sub: a.state === "error" ? t("dl.failed") : a.percent == null ? t("overhaul.loading") : `${a.percent}%`, mark: "download", bar: a.state === "error" ? [1, "low"] : [(a.percent ?? 0) / 100, "download"],
      button: a.state === "running" ? { html: icon("x"), label: t("notch.cancelDownload"), run: () => invoke("plugin_cancel_download", { id: a.id }) } : null }),
  },
  capture: { show: "mark text", mark: captureIcon, text: captureNames, label: (a) => `${captureLabel(a)}: ${captureNames(a)}`, card: (a) => captureCard(a) },
  tray: { show: "mark text", mark: () => "tray", text: (a) => String(a.count), label: (a) => t("notch.trayCount").replace("{n}", () => String(a.count)), card: () => null },
  agent: { ...agentLook("working"), tick: 30000 },
  "agent-waiting": agentLook("waiting"),
  "agent-error": agentLook("error"),
  "agent-done": agentLook("done"),
};

const captureCard = (use) => ({ title: captureNames(use), sub: captureLabel(use), mark: captureIcon(use) });
const playButton = () => ({ html: N.media.playing ? MEDIA_SVG.pause : MEDIA_SVG.play, label: t("w.playPause"), title: N.media.title, run: togglePlay });
const songCard = () => ({ art: true, title: N.media.title || N.media.artist, sub: N.media.title ? N.media.artist : "", song: true, button: playButton() });

async function togglePlay() {
  const { media } = N;
  if (!media) return;
  const playing = !media.playing;
  const done = await invoke("media_toggle");
  // Shown at once, unless the player's own answer is already here.
  if (done === false || N.media !== media) return;
  Object.assign(media, { position_ms: mediaPosition(media) ?? media.position_ms, fetchedAt: Date.now(), playing });
  repaint();
}

export const capturing = () => N.live.capture !== false && !!(N.capture.microphone.length || N.capture.camera.length);

/** What the card says now; null when only the tray's files are worth showing. */
export function cardContent(activity = currentActivity()) {
  if (activity) return LOOKS[activity.kind].card(activity) || idleCard();
  return idleCard();
}
function idleCard() {
  if (hasRecentMedia()) return songCard();
  if (capturing()) return captureCard(N.capture);
  if (N.tray.length) return null;
  // The other thing people glance at the edge of the screen for.
  const { time, date } = clockParts(new Date(), curLang());
  return { big: true, title: time, sub: date };
}

const parts = Object.fromEntries(["nl-ring", "nl-text", "nl-agent", "nl-state"].map((id) => [id, document.getElementById(id)]));
const tab = pill.querySelector(".nl");
/** Swap an icon only when it is another one, so its animation keeps going. */
function setIcon(el, name) {
  if (el.dataset.icon === (name || "")) return;
  el.dataset.icon = name || "";
  el.innerHTML = name ? icon(name) : "";
}

let lastKind = "";
let ticking = null;
let expiry = null;

/** Paint the tab, and the card if it is open. */
export function repaint() {
  const activity = N.canLive ? currentActivity() : null;
  const kind = activity?.kind || "";
  const look = LOOKS[kind];
  if (kind !== lastKind) {
    // Worth a glance even while the tab is out of the way.
    if (lastKind === "timer" || ["battery", "charging", "capture"].includes(kind)) nudgePresence();
    if (lastKind) body.classList.remove(`act-${lastKind}`);
    if (kind) body.classList.add(`act-${kind}`);
    // The new content fades in instead of jumping into place.
    if (kind) { tab.classList.remove("swap"); void tab.offsetWidth; tab.classList.add("swap"); }
    lastKind = kind;
  }
  body.classList.toggle("live", !!activity);
  body.classList.toggle("capturing", capturing());
  tab.dataset.show = look?.show || "";
  tab.classList.toggle("busy", !!look?.busy?.(activity));
  parts["nl-text"].textContent = look?.text ? look.text(activity) : "";
  if (look?.ring) parts["nl-ring"].style.strokeDashoffset = String(100 - look.ring(activity) * 100);
  setIcon(parts["nl-agent"], look?.mark?.(activity));
  setIcon(parts["nl-state"], look?.state);
  for (const name of Object.keys(AGENT_NAMES)) body.classList.toggle(`agent-${name}`, activity?.provider === name);
  const label = look?.label?.(activity);
  pill.setAttribute("aria-label", label ? `${label}. ${t("notch.show")}` : t("notch.show"));
  fitTab(!!activity);
  // Tick only while something counts; a passing state repaints once, at its end.
  clearInterval(ticking);
  clearTimeout(expiry);
  ticking = look?.tick ? setInterval(() => { if (!document.hidden) repaint(); }, look.tick) : null;
  expiry = activity?.until ? setTimeout(repaint, Math.max(50, activity.until - Date.now() + 20)) : null;
  if (N.cardOpen) paintCard();
}

/** The capsule is as wide as what it says. */
function fitTab(live) {
  if (!live) { pill.style.removeProperty("--live-w"); return; }
  const shown = [...tab.children].filter((el) => getComputedStyle(el).display !== "none");
  const gap = parseFloat(getComputedStyle(tab).columnGap) || 0;
  const width = shown.reduce((sum, el) => sum + (el === parts["nl-text"] ? el.scrollWidth : el.getBoundingClientRect().width), 0);
  pill.style.setProperty("--live-w", `${Math.ceil(Math.max(56, Math.min(200, width + gap * Math.max(0, shown.length - 1) + 24)))}px`);
}

// Several ongoing things take turns.
setInterval(() => {
  if (N.canLive && !document.hidden && !N.cardOpen && (anyAgent() || N.focusTimers.length || N.download)) repaint();
}, TURN_MS);
