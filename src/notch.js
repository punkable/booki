/* Booki notch: a small, always reliable handle shown while the dock is tucked
   away. Its own window, so the click target stays rock-solid.

   notch/state.js     what it knows
   notch/activity.js  the one thing worth a glance, and how each kind looks
   notch/agents.js    AI agents at work, for the card
   notch/card.js      the card under the pointer
   notch/tray.js      files left on it
   notch/presence.js  when it steps out of the way
   notch/surface.js   which part of the window takes clicks and blur
   notch/toast.js     messages
   notch/drag.js      click and drag */
import { config as configApi, emitNotchMenu, invoke, onAgentActivity, onConfigChanged, onDownloadEvent, onNotchNear, onScreen } from "./api.js";
import { icon } from "./icons.js";
import { imageSrc } from "./image-src.js";
import { showBookiMenu } from "./native-context-menu.js";
import { applyTheme } from "./theme.js";
import { paintedLook } from "./system-look.js";
import { ensureLang, t } from "./i18n.js";
import { resolveNotchMode } from "./notch-mode.js";
import { batteryState, captureState, dndState, mediaState, placeState, volumeState } from "./live-state.js";
import { applyMaterial } from "./material.js";
import { N, body, inTauri, pausedMediaLeft, pill, toasting } from "./notch/state.js";
import { clearAgents, recordAgent } from "./notch/agents.js";
import { recordDownload, repaint } from "./notch/activity.js";
import { closeCard, closeIfEmpty, learnManners } from "./notch/card.js";
import { nudgePresence, paintPresence, paintScene, setPointerNear, setScreen, yieldsScreen } from "./notch/presence.js";
import { scheduleHitReport } from "./notch/surface.js";
import { makeRoom } from "./notch/tray.js";
import "./notch/toast.js";
import "./notch/drag.js";

// ─── Settings ─────────────────────────────────────────────────────────────
const focusTimersOf = (items = []) => items.flatMap((item) => item.kind === "group" ? focusTimersOf(item.children)
  : item.kind === "widget" && ["focus", "timer"].includes(item.widget) && item.style?.endsAt ? [item.style] : []);

let hoverTimer = null;
let generation = 0;
let nativeNotch = false;
async function applyLook() {
  const mine = ++generation;
  try {
    const cfg = await configApi.get();
    nativeNotch = cfg.dockEngine !== "page";
    await ensureLang(cfg.language || "system");
    if (mine !== generation) return;
    pill.title = t("notch.show");
    applyTheme(cfg);
    const look = paintedLook(cfg);
    N.hoverTrigger = cfg.notchTrigger === "hover";
    N.revealDelay = Math.max(0, Math.min(1500, Number(cfg.revealDelay ?? 300) || 0));
    clearTimeout(hoverTimer);
    if (!N.hoverTrigger && !pill.matches(":focus-visible") && !pill.matches(":hover")) closeCard();
    N.presenceMode = ["always", "edge"].includes(cfg.notchVisibility) ? cfg.notchVisibility : "auto";
    N.focusTimers = focusTimersOf(cfg.pinned);
    N.agentsOn = cfg.notchAgents !== false;
    if (!N.agentsOn) clearAgents();
    N.live = { media: true, timer: true, battery: true, volume: true, ...(cfg.notchLive || {}) };
    N.musicWhilePlaying = cfg.notchMusic === "playing";
    const edge = cfg.edge || "bottom";
    const shape = resolveNotchMode(cfg);
    body.classList.toggle("vertical", edge === "left" || edge === "right");
    // The smart dot is placed like the floating pill.
    for (const [name, mode] of [["peek", "attached"], ["floating", "floating"], ["smart", "smart"]]) body.classList.toggle(name, shape === mode);
    for (const name of ["top", "bottom", "left", "right"]) body.classList.toggle(`edge-${name}`, name === edge);
    // Hovering already summons the dock with that trigger, so no card then.
    N.canLive = edge === "top" || edge === "bottom";
    N.canPeek = N.canLive && !N.hoverTrigger;
    body.classList.toggle("peekable", N.canLive);
    if (!N.canPeek) closeCard();
    makeRoom();
    followMedia();
    repaint();
    applyMaterial(look);
    paintScene();
    scheduleHitReport();
  } catch (_) { /* keep what is painted */ }
}
applyLook();
onConfigChanged(applyLook);
matchMedia("(prefers-reduced-transparency: reduce)").addEventListener("change", applyLook);

// ─── Readings ─────────────────────────────────────────────────────────────
const MEDIA_PEEK_MS = 5000;
const VOLUME_FLASH_MS = 2000;
const CHARGE_FLASH_MS = 2500;
const CAPTURE_FLASH_MS = 3500;
const trackOf = (media) => (media?.playing ? `${media.title || ""}\u0000${media.artist || ""}` : "");

let track = "";
let pausedTimer = null;
let wasPlaying = false;
function followMedia(now = mediaState.value) {
  clearTimeout(pausedTimer);
  if (now === undefined) return;
  N.media = N.canLive || N.place === "video" ? now : null;
  // Readings only come when something changes: a song that just stopped was
  // heard until now, however long ago it was announced.
  if (N.media?.playing || wasPlaying || !N.mediaSeenAt) N.mediaSeenAt = Date.now();
  wasPlaying = !!N.media?.playing;
  closeIfEmpty();
  const next = trackOf(N.media);
  const fresh = next && next !== track;
  paintScene();
  if (fresh && !N.watching) {
    N.mediaPeekUntil = Date.now() + MEDIA_PEEK_MS;
    // The next song is worth a glance even while the tab is out of the way.
    if (track && !yieldsScreen()) nudgePresence();
  }
  if (next || !N.media) track = next;
  const art = imageSrc(N.media?.thumb || "");
  for (const id of ["nl-art-img", "nc-art-img", "nc-glow"]) {
    const img = document.getElementById(id);
    if (art) { if (img.getAttribute("src") !== art) img.src = art; } else img.removeAttribute("src");
  }
  body.classList.toggle("has-art", !!art);
  repaint();
  // A paused song stays in the card for a minute, then the notch lets it go.
  const left = pausedMediaLeft();
  if (N.media && !N.media.playing && left > 0) pausedTimer = setTimeout(() => followMedia(), left + 50);
}
mediaState.subscribe(followMedia);

batteryState.subscribe((now) => {
  // Plugging the charger in gets a short confirmation, like a phone's.
  if (N.battery && !N.battery.charging && now?.charging) N.chargeFlash = { level: now.level, until: Date.now() + CHARGE_FLASH_MS };
  N.battery = now;
  repaint();
});

// The volume keys, the mixer or the dock's wheel. The first reading only sets
// where it stands.
let volume = null;
volumeState.subscribe((now) => {
  if (!now) return;
  const changed = volume && (volume.level !== now.level || volume.muted !== now.muted);
  volume = now;
  if (!changed || !N.canLive) return;
  N.volumeFlash = { ...now, until: Date.now() + VOLUME_FLASH_MS };
  repaint();
});

// Who is using the microphone or the camera: named when it starts, then a dot.
captureState.subscribe((now) => {
  const use = { microphone: now?.microphone || [], camera: now?.camera || [] };
  const before = new Set([...N.capture.microphone.map((name) => `m${name}`), ...N.capture.camera.map((name) => `c${name}`)]);
  const started = { microphone: use.microphone.filter((name) => !before.has(`m${name}`)), camera: use.camera.filter((name) => !before.has(`c${name}`)) };
  N.capture = use;
  N.captureFlash = started.microphone.length || started.camera.length ? { ...started, until: Date.now() + CAPTURE_FLASH_MS } : null;
  body.classList.toggle("capturing-camera", N.live.capture !== false && use.camera.length > 0);
  repaint();
  closeIfEmpty();
});

placeState.subscribe((place) => {
  N.place = place || "desk";
  learnManners();
  if (!N.canLive) followMedia();
  paintScene();
});

document.getElementById("notch-dnd").innerHTML = icon("moon");
// A song without a cover still looks like a song.
for (const id of ["nl-art-img", "nc-art-img"]) document.getElementById(id).insertAdjacentHTML("afterend", icon("music"));
dndState.subscribe((on) => body.classList.toggle("dnd", on === true));

onDownloadEvent(recordDownload);
onScreen((screen) => { setScreen(screen); learnManners(); });
onNotchNear(setPointerNear);

// ─── AI agents ────────────────────────────────────────────────────────────
// Listed in the card; never a reason to show or change the notch by itself.
function agentsChanged() { makeRoom(); repaint(); closeIfEmpty(); }
onAgentActivity((agent) => { if (N.agentsOn) { recordAgent(agent); agentsChanged(); } });
if (inTauri) invoke("agent_activity").then((list) => { (Array.isArray(list) ? list : []).forEach(recordAgent); agentsChanged(); }).catch(() => {});

// ─── Pointer and menu ─────────────────────────────────────────────────────
// Optional: the pointer alone brings the dock back.
pill.addEventListener("pointerenter", () => {
  if (!N.hoverTrigger) return;
  clearTimeout(hoverTimer);
  hoverTimer = setTimeout(() => { if (N.hoverTrigger) invoke("reveal_dock").catch(() => {}); }, N.revealDelay);
});
pill.addEventListener("pointerleave", () => clearTimeout(hoverTimer));

// Play the entrance each time the window is shown, so dock → notch reads as
// one movement. The class must not outlive it, or the tab could never fade out.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState !== "visible") return;
  if (nativeNotch) { repaint(); scheduleHitReport(); return; } // it takes over one that is already there
  repaint(); // what counted or ended while it was hidden
  pill.classList.remove("notch-enter");
  void pill.offsetWidth; // restart the animation
  pill.classList.add("notch-enter");
  const end = () => pill.classList.remove("notch-enter");
  pill.addEventListener("animationend", end, { once: true });
  setTimeout(end, 600);
  scheduleHitReport();
});

// Right click brings the dock back with its own menu, so both share one. The
// small native menu remains for when the dock cannot come back (a fullscreen
// app owns the screen).
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  event.stopPropagation();
  if (!inTauri || toasting()) { showBookiMenu(event); return; }
  invoke("notch_reveal_for_menu").then((revealed) => (revealed ? emitNotchMenu() : showBookiMenu(event))).catch(() => showBookiMenu(event));
});

paintPresence();
scheduleHitReport();
if (inTauri) invoke("page_ready").catch(() => {});
