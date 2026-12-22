/* Out of the way while you work. "always" keeps the tab on screen whenever the
   dock is tucked away; "auto" steps aside for a fullscreen app and dims over a
   maximized one (people spend the day in a maximized browser, so it must not
   vanish there, #145); "edge" keeps it out of sight everywhere. Either way it
   comes back when the pointer nears the edge, while it is being used, and for
   a few seconds when something new happens. */
import { invoke } from "../api.js";
import { overMaximized } from "../notch-mode.js";
import { N, body, inTauri, toasting } from "./state.js";
import { scheduleHitReport } from "./surface.js";
import { closeCard } from "./card.js";
import { repaint } from "./activity.js";

const NEAR_LINGER_MS = 900;
const NUDGE_MS = 4000;
let nearTimer = null;
let nudgeTimer = null;

const inUse = () => N.pointerNear || N.cardOpen || N.drag || N.dragging || N.dropping;

/** The app in front gets the whole edge, as Settings > Dock > Notch says. */
export function yieldsScreen() {
  if (N.presenceMode === "always" || N.place === "creative" || N.screen === "free") return false;
  const over = overMaximized(N.live);
  return N.screen === "fullscreen" ? over !== "full" : over === "hide";
}

function wantsAway(now) {
  if (toasting() || inUse() || N.presenceMode === "always") return false;
  if (N.watching || N.scene === "game") return true;
  // A creative app keeps the notch even when its window is maximized.
  if (N.place === "creative" || now < N.nudgeUntil) return false;
  return N.presenceMode === "edge" || yieldsScreen();
}

/** Still there over a maximized window, only quieter. */
function wantsSlim(now) {
  return N.presenceMode === "auto" && N.screen === "maximized" && N.place !== "creative"
    && overMaximized(N.live) === "dim" && !inUse() && !toasting() && now >= N.nudgeUntil;
}

export function paintPresence() {
  const now = Date.now();
  const away = wantsAway(now);
  const preparing = !away && !toasting() && (N.watching || N.scene === "game") && !N.cardOpen;
  const changed = body.classList.contains("away") !== away || body.classList.contains("preparing") !== preparing;
  body.classList.toggle("away", away);
  body.classList.toggle("slim", !away && wantsSlim(now));
  body.classList.toggle("preparing", preparing);
  if (changed) scheduleHitReport();
}

export function paintScene() {
  // A streaming title alone can also mean browsing or paused playback. Windows
  // reports playback for the whole PC, so this is a hint, not a tab's identity.
  const auto = N.presenceMode !== "always";
  N.watching = auto && N.live.hideVideo !== false && N.place === "video" && !!N.media?.playing;
  const game = auto && N.place === "game";
  const next = N.watching ? "video" : game ? "game" : ["creative", "code"].includes(N.place) ? N.place : "desk";
  const changed = next !== N.scene;
  N.scene = next;
  for (const name of ["game", "video", "code", "creative"]) body.classList.toggle(`scene-${name}`, next === name);
  // Do not keep a card open over a picture that just came forward, unless the
  // pointer is already there to use it.
  if ((N.watching || game) && !N.pointerNear && N.cardOpen) closeCard();
  if (changed) repaint();
  paintPresence();
}

/** Show the tab for a moment: something changed that is worth a glance. */
export function nudgePresence(ms = NUDGE_MS) {
  if (N.watching || N.scene === "game" || N.presenceMode === "always") return;
  N.nudgeUntil = Date.now() + ms;
  clearTimeout(nudgeTimer);
  nudgeTimer = setTimeout(paintPresence, ms + 20);
  paintPresence();
}

export function setScreen(value) {
  if (value === N.screen) return;
  N.screen = value;
  repaint();
  paintPresence();
}

export function setPointerNear(near) {
  clearTimeout(nearTimer);
  if (near) {
    N.pointerNear = true;
    paintPresence();
    return;
  }
  // Leaving by a few pixels should not blink it away.
  nearTimer = setTimeout(() => { N.pointerNear = false; paintPresence(); }, NEAR_LINGER_MS);
}

// Each time the notch is shown, ask where things stand, so it starts out of the
// way instead of flashing in and then leaving.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") {
    clearTimeout(nearTimer);
    N.pointerNear = false;
  } else if (N.presenceMode !== "always" && inTauri) {
    invoke("notch_screen").then((value) => setScreen(value || "free")).catch(() => {});
  }
});
