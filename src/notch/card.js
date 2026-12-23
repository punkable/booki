/* The tab opens into a small card under the pointer: what is going on now, and
   the tray's files below it. Clicking the card still brings the dock back, so
   the notch never stops being the dock's handle. */
import { icon } from "../icons.js";
import { dock as dockApi, invoke } from "../api.js";
import { t } from "../i18n.js";
import { onMaterialSettled } from "../material.js";
import { MEDIA_SVG } from "../dock/widget-view.js";
import { seekBar } from "../seek-bar.js";
import { N, body, inTauri, pill, hasRecentMedia } from "./state.js";
import { capturing, cardContent, currentActivity } from "./activity.js";
import { agentDuration, agentIcon, agentLabel, agentRows, anyAgent, AGENT_NAMES } from "./agents.js";
import { followMorph, reportNow } from "./surface.js";
import { paintPresence } from "./presence.js";

const byId = (id) => document.getElementById(id);
const row = byId("nc-now");
const title = byId("nc-title");
const sub = byId("nc-sub");
const mark = byId("nc-agent");
const button = byId("nc-play");
const bar = byId("nc-bar");
const keys = [["nc-prev", "prev", "w.prev", "media_prev"], ["nc-next", "next", "w.next", "media_next"]].map(([id, glyph, label, command]) => {
  const key = byId(id);
  key.innerHTML = MEDIA_SVG[glyph];
  key.dataset.label = label;
  key.addEventListener("pointerdown", (event) => event.stopPropagation());
  key.addEventListener("click", (event) => { event.stopPropagation(); invoke(command).catch(() => {}); });
  return key;
});
const files = byId("nc-files");
const agents = byId("nc-agents");
const RESTS_WITHIN_PX = 8;
const MORE_AFTER_MS = 450;
const GLANCE_MS = 700;
const READ_MS = 1600;
const CLOSE_AFTER_MS = 160;

const song = seekBar(bar, { media: () => (bar.dataset.tone === "media" ? N.media : null), label: () => t("media.seek") });
const SEEK_ATTRIBUTES = ["role", "tabindex", "aria-label", "aria-valuemin", "aria-valuemax", "aria-valuenow", "aria-valuetext"];

function paintBar(content) {
  if (song.dragging) return;
  if (content?.song) { bar.dataset.tone = "media"; song.paint(); return; }
  bar.classList.remove("can-seek");
  for (const name of SEEK_ATTRIBUTES) bar.removeAttribute(name);
  const [fraction, tone] = content?.bar || [null, ""];
  bar.dataset.tone = tone;
  bar.hidden = fraction == null;
  if (fraction != null) bar.firstElementChild.style.transform = `scaleX(${Math.max(0, Math.min(1, fraction))})`;
}

let run = null; // what the round button does now
export function paintCard() {
  const content = cardContent();
  row.hidden = !content;
  body.classList.toggle("card-clock", !!content?.big);
  body.classList.toggle("card-art", !!content?.art);
  body.classList.toggle("card-files", showsFiles());
  body.classList.toggle("card-agents", showsAgents());
  body.classList.toggle("card-small", !!small);
  paintAgents();
  // Small shows one line: what is going on, else who is at work, else files.
  const all = (content ? 62 : 4) + (showsAgents() ? AGENTS_PX : 0) + (showsFiles() ? 46 : 0);
  pill.style.setProperty("--card-h", `${small ? 42 : all}px`);
  title.textContent = content?.title || "";
  sub.textContent = content?.sub || "";
  mark.hidden = !content?.mark;
  if (content?.mark && mark.dataset.icon !== content.mark) { mark.innerHTML = icon(content.mark); mark.dataset.icon = content.mark; }
  paintBar(content);
  button.hidden = !content?.button;
  if (content?.button) {
    if (button.dataset.html !== content.button.html) { button.innerHTML = content.button.html; button.dataset.html = content.button.html; }
    button.setAttribute("aria-label", content.button.label);
    button.title = content.button.title || content.button.label;
  }
  run = content?.button?.run || null;
  // A song also goes back and forward; its cover lends the card its colour.
  for (const key of keys) { key.hidden = !content?.song; key.title = t(key.dataset.label); key.setAttribute("aria-label", key.title); }
}

/** One line: a single agent says what it does and since when; several, who. */
function paintAgents() {
  const rows = showsAgents() ? agentRows() : [];
  agents.replaceChildren(...rows.map(({ provider, state, since }) => {
    const label = agentLabel(state, provider);
    const chip = document.createElement("span");
    chip.className = "nc-chip";
    chip.dataset.state = state;
    chip.dataset.agent = provider;
    chip.title = `${label.replace("…", "")} · ${agentDuration(since)}`;
    chip.setAttribute("aria-label", chip.title);
    chip.innerHTML = `<span class="nc-chip-mark">${icon(agentIcon(provider))}</span><span class="nc-chip-text"></span><span class="nc-chip-state">${icon(`agent-${state}`)}</span>`;
    chip.querySelector(".nc-chip-text").textContent = rows.length === 1 ? chip.title : AGENT_NAMES[provider];
    return chip;
  }));
}
/** What the window must hold besides what is going on now. */
export const AGENTS_PX = 34;
export const showsAgents = () => N.agentsOn && anyAgent();

const showsFiles = () => N.tray.length > 0 && N.live.tray !== false;

/** Worth a card. A clock alone is not: the taskbar already shows it, and a big
 *  empty card just covers what the person is working on. */
const hasContent = () => !!currentActivity() || hasRecentMedia() || capturing() || showsFiles() || showsAgents();

let watch = null;
let intent = null;
let small = false;
let openedAt = 0;
let touched = false;

/** What Rust has learnt about opening here: how long to wait, or not to. */
let manner = { waitMs: 420, opens: true };
const situation = () => `${N.place || "desk"}/${N.screen || "free"}`;
export function learnManners(wanted = null) {
  if (!inTauri) return;
  invoke("notch_manner", { situationName: situation(), wanted }).then((next) => { if (next) manner = next; }).catch(() => {});
}

/** `glance` opens it small, over as little as possible; resting there brings
 *  the rest. The keyboard opens all of it. */
function openCard({ glance = false } = {}) {
  if (N.watching || N.scene === "game") return;
  if (!N.canPeek || N.cardOpen || N.drag || N.dropping || !hasContent()) return;
  N.cardOpen = true;
  small = glance; openedAt = Date.now(); touched = false;
  paintCard();
  if (glance) soon(openRest, MORE_AFTER_MS);
  // The window can turn click-through under a still pointer and never send
  // pointerleave; close as soon as the pointer is really elsewhere.
  clearInterval(watch);
  watch = setInterval(() => {
    if (!song.dragging && !pill.matches(":hover") && !pill.contains(document.activeElement)) closeCard();
    else if (N.media?.playing && !bar.hidden && bar.dataset.tone === "media") song.paint();
  }, 1000);
  pill.classList.add("mat-wait");
  clearTimeout(leaving);
  body.classList.remove("card-leaving");
  body.classList.add("card");
  followMorph();
}

function openRest() {
  if (!N.cardOpen || !small || !pill.matches(":hover")) return;
  small = false; paintCard(); followMorph();
}

/** Used, or read for a while: welcome. Gone at once: it was in the way.
 *  Anything between says nothing. */
function judge() {
  const lasted = Date.now() - openedAt;
  if (touched || lasted >= READ_MS + CLOSE_AFTER_MS) learnManners(true);
  else if (lasted < GLANCE_MS + CLOSE_AFTER_MS) learnManners(false);
}

let leaving = null;
export function closeCard() {
  clearTimeout(intent);
  clearInterval(watch);
  if (!N.cardOpen) return;
  N.cardOpen = false;
  if (openedByPointer) judge();
  openedByPointer = false;
  // Windows takes the blur away a beat after we ask. Shrinking first left a
  // blurred sheet the size of the card: hold the card, solid, until it is gone.
  if (body.classList.contains("native-material") && body.classList.contains("surface-glass")) {
    pill.classList.add("mat-wait");
    body.classList.add("card-leaving");
    clearTimeout(leaving);
    leaving = setTimeout(finishClose, 250);
    reportNow();
    return;
  }
  finishClose();
}
function finishClose() {
  clearTimeout(leaving);
  if (N.cardOpen) return;
  small = false;
  body.classList.remove("card", "card-leaving", "card-files", "card-agents", "card-small");
  followMorph();
  paintPresence();
}
// Solid until the blur is confirmed behind it and its morph has settled; a
// translucent card without blur showed the desktop for a moment.
onMaterialSettled((shapes) => {
  if (body.classList.contains("card-leaving")) { if (!shapes) finishClose(); return; }
  if (shapes && !pill.getAnimations().some((a) => a.playState === "running")) pill.classList.remove("mat-wait");
});

// The pointer came to rest on the notch while Rust drew it (bar/notch.rs).
void dockApi.onNotchOpen(() => {
  setTimeout(() => { openCard({ glance: true }); openedByPointer = N.cardOpen; }, 60);
});

/** Nothing is worth a card any more. */
export function closeIfEmpty() { if (N.cardOpen && !hasContent()) closeCard(); }

const soon = (fn, ms) => { clearTimeout(intent); intent = setTimeout(fn, ms); };
let openedByPointer = false;
let rest = null; // where the pointer came to rest
// Passing over it does nothing: the pointer has to stop there first.
function resting(event) {
  if (N.cardOpen || !manner.opens || !N.canPeek || (N.live.hoverPreview !== true && !showsFiles() && !showsAgents())) return;
  if (event.type === "pointermove" && rest && Math.hypot(event.clientX - rest.x, event.clientY - rest.y) < RESTS_WITHIN_PX) return;
  rest = { x: event.clientX, y: event.clientY };
  soon(() => {
    if (!pill.matches(":hover")) return;
    openCard({ glance: true });
    openedByPointer = N.cardOpen;
  }, manner.waitMs);
}
pill.addEventListener("pointerenter", resting);
pill.addEventListener("pointermove", resting);
pill.addEventListener("pointerdown", () => { touched = true; }, true);
pill.addEventListener("pointerleave", () => { rest = null; if (!N.dragging) soon(closeCard, CLOSE_AFTER_MS); });
// Keyboard: focusing the pill opens the same card, so its controls are reachable.
pill.addEventListener("focus", () => { if (pill.matches(":focus-visible")) { clearTimeout(intent); openCard(); } });
pill.addEventListener("focusout", (e) => { if (!pill.contains(e.relatedTarget)) soon(closeCard, 220); });

for (const el of [button, files]) el.addEventListener("pointerdown", (e) => e.stopPropagation());
button.addEventListener("click", async (e) => {
  e.stopPropagation();
  try { await run?.(); } catch (_) { /* gone meanwhile; the next reading tells the truth */ }
});
pill.addEventListener("keydown", (e) => {
  // What is inside the card keeps its own Enter and Space.
  if (e.target !== pill || (e.key !== "Enter" && e.key !== " ")) return;
  e.preventDefault();
  invoke("notch_reveal").catch(() => {});
});
// A hidden notch starts again from the tab.
document.addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") closeCard(); else learnManners(); });
learnManners();
