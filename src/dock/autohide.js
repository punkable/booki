/* Auto-hide: when the bar tucks into the notch and when it comes back. */

import { dock as dockApi } from "../api.js";
import { batteryState } from "../live-state.js";
import { decideVisible, wantsHidden } from "./visibility-policy.js";
import { t } from "../i18n.js";
import { S } from "./state.js";
import { reportHitRects, reportDockMaterial } from "./hit-regions.js";
import { applyFrame } from "./frame.js";
import { stopPolls, startPolls } from "./live-widgets.js";
import { reduceMotion } from "./motion.js";
import { focusTuckWanted, onFocusDndChange } from "./focus-dnd.js";
import { nativeBar } from "./native-bar.js";

// ───────────────────────── Auto-hide ─────────────────────────
// The bar that Rust draws decides this itself (src-tauri/src/bar/comings.rs):
// here it is only asked, and what it does arrives in native-acts.js.
// Modes: "off" (always visible) · "smart" (hide when a window covers the dock,
// driven by the backend occlusion watcher) · "edge" (hide, reveal on hover).

/** What Rust sees around the dock, always whole (watch/screen.rs). */
let scene = { desktop: false, occluded: false, fullscreen: false, away: false };
let blackoutTimer = null;
let occRevealTimer = null; // debounce for the smart-mode auto-reveal
let hiddenBeforeFullscreen = false;
const SMART_REVEAL_DELAY = 1100;

function hideInFullscreenEnabled() {
  return S.cfg.hideInFullscreen !== false;
}

function clearFsTimers() {
  clearTimeout(blackoutTimer);
  blackoutTimer = null;
  clearTimeout(occRevealTimer);
  occRevealTimer = null;
  clearTimeout(S.hideTimer);
  S.hideTimer = null;
}

let low = false;

function fullscreenAlert(kind, message) {
  if (!S.fullscreen || S.cfg.notchLive?.[kind] === false || S.captureActive) return;
  clearTimeout(blackoutTimer);
  dockApi.notchToast(message, "").catch(() => {});
  blackoutTimer = setTimeout(() => {
    if (S.fullscreen) dockApi.hideAll().catch(() => {});
  }, 3000);
}

function onBattery(battery) {
  if (nativeBar()) return;
  const critical = !!battery && !battery.charging && battery.level <= 10;
  if (critical && !low && S.fullscreen) fullscreenAlert("criticalPower", t("notch.batteryLow"));
  low = critical && !!S.fullscreen;
}
batteryState.subscribe(onBattery);

function onFullscreen(value) {
  if (value && S.cfg.captureVisible && S.captureActive) return;
  if (!!value === !!S.fullscreen) return;
  clearFsTimers();
  if (value) {
    // Opt-out: stay visible. Do NOT set `fullscreen` or pinOpen/tryTuck break.
    if (!hideInFullscreenEnabled()) return;
    S.fullscreen = true;
    low = false;
    hiddenBeforeFullscreen = S.hiddenState;
    S.pinnedReveal = false;
    S.hiddenState = true;
    stopPolls(); // fullscreen game/movie → go fully idle
    document.body.classList.add("tucked");
    dockApi.hideAll().catch(() => {});
    if (S.cfg.notchLive?.criticalPower !== false) batteryState.refresh().catch(() => {});
  } else {
    S.fullscreen = false;
    low = false;
    const wasTucked = hiddenBeforeFullscreen;
    hiddenBeforeFullscreen = false;
    document.body.classList.remove("tucked");
    // clear_fullscreen_blackout must finish before hide/reveal or Rust no-ops.
    void (async () => {
      await dockApi.clearFullscreenBlackout().catch(() => {});
      await dockApi.notchToastDismiss().catch(() => {});
      // Another app went fullscreen meanwhile: its blackout wins.
      if (S.fullscreen) return;
      // Restore the pre-FS visibility for every hide mode, not only smart+click.
      // setupAutoHide() starts edge visible — that would pop a tucked dock open.
      if (wasTucked && !(hideMode() === "smart" && scene.desktop && !S.manualHide)) {
        S.hiddenState = true;
        stopPolls();
        document.body.classList.add("tucked");
        await dockApi.hideDock(S.cfg.edge).catch(() => {});
      } else if (hideMode() === "off") {
        S.hiddenState = false;
        startPolls();
        document.body.classList.add("revealing");
        await dockApi.revealDock().catch(() => {});
        applyFrame();
        setTimeout(() => document.body.classList.remove("revealing"), 380);
      } else {
        S.hiddenState = false;
        setupAutoHide();
      }
    })();
  }
}

export function hideMode() {
  return S.cfg.autoHideMode || (S.cfg.autoHide ? "edge" : "off");
}

let handoffTimer = null; let revealTimer = null;
// Matches the CSS: leaving takes --dur-2, arriving --dur-4.
const HIDE_MS = 167;
const REVEAL_MS = 250;

export function setHidden(v) {
  if (nativeBar()) { dockApi.barAsk(v ? "tuck" : "out").catch(() => {}); return; }
  if (v === S.hiddenState) return;
  S.hiddenState = v;
  clearTimeout(handoffTimer); clearTimeout(revealTimer);
  if (v) document.body.classList.remove("revealing");
  // Fully STOP the widget poll while tucked away (not just skip it) — a truly
  // idle dock burns no timer wakeups; it resumes the moment it reappears.
  if (v) stopPolls();
  else startPolls();
  if (v) {
    // The window is about to go away — the pointer can't be "inside" anymore.
    // (Windows won't fire pointerout for a window that hides under the cursor.)
    S.pointerInside = false;
    // Slide the bar into its edge, then hand off to the notch window (and
    // hide the dock window) once it is out of sight.
    document.body.classList.add("tucked");
    // Drop the native blur now, not when the window hides: an open folder
    // or panel left its blur floating where the dock had been.
    reportDockMaterial();
    handoffTimer = setTimeout(() => {
      if (S.hiddenState) dockApi.hideDock(S.cfg.edge);
    }, reduceMotion() ? 0 : HIDE_MS + 16);
  } else {
    // Show the dock window (and hide the notch), make sure it's sized to the full
    // bar, then slide the bar back in. Force the stage fully interactive during
    // the reveal animation so early clicks aren't lost to stale hit rects.
    document.body.classList.add("revealing");
    dockApi.revealDock();
    applyFrame();
    setTimeout(() => {
      if (S.hiddenState) return;
      document.body.classList.remove("tucked");
      // Two frames: the first of the reveal is then on screen over the
      // notch, and the notch can leave without a moment showing both.
      requestAnimationFrame(() => requestAnimationFrame(() => {
        if (!S.hiddenState) dockApi.notchHandoff?.().catch(() => {});
      }));
    }, 40);
    revealTimer = setTimeout(() => {
      document.body.classList.remove("revealing");
      reportHitRects();
    }, 40 + REVEAL_MS + 30);
  }
}

// ─── The ONE rule of hiding ───────────────────────────────────────────────
// The dock NEVER tucks away while you're using it: pointer on the bar, a drag
// in flight, an open group/menu/popover. Timers and occlusion signals don't
// hide directly — they go through tryTuck(), which defers until the gesture
// ends; the pointer leaving the window is what finishes a deferred hide.
// The auto-hide delay is purely a grace period AFTER you leave, never a
// countdown while you're on the dock.

// Snapshot of everything the visibility policy needs. Built in ONE place so
// every caller below decides from the same inputs — the old code had each of
// reveal(), tryTuck() and onOcclusionSignal() testing a different subset of the
// flags in a different order, which is how a fix for one case kept breaking
// another.
function visibilityState() {
  return {
    mode: hideMode(),
    trigger: S.cfg.notchTrigger || "click",
    fullscreen: S.fullscreen,
    previewing: S.previewing,
    occluded: scene.occluded,
    desktop: scene.desktop,
    manualHide: S.manualHide,
    summoned: S.pinnedReveal,
    draggingFile: S.draggingFile,
    pointerInside: S.pointerInside,
    focusTuck: focusTuckWanted() || scene.away,
    capturing: !!S.cfg.captureVisible && S.captureActive,
  };
}

// Would the current mode want the dock hidden right now (ignoring the user's
// ongoing interaction)?
export function wantsHideNow() {
  // Before the settings are read there is nothing to decide by.
  return !!S.cfg && wantsHidden(visibilityState());
}

// Anything mid-use that a hide would yank out from under the user.
// Note: pinnedReveal alone is NOT enough — occlusion must still be able to
// tuck a notch-summoned dock once the user is working in another app.
function interacting() {
  return (
    S.pointerInside || S.dragging || S.draggingFile || S.stackOpen ||
    !!S.edgeMove || document.body.classList.contains("menu-open") ||
    !!document.querySelector(".trash-pop, .note-editor, .coach, .productivity-panel")
  );
}

// Hide if the user isn't mid-something; otherwise wait — the pointer-out
// handler re-checks when they actually leave.
function tryTuck() {
  if (S.fullscreen || S.previewing || !wantsHideNow()) return;
  if (interacting()) return; // deferred: pointer-out / gesture-end re-checks
  setHidden(true);
}

export function setupAutoHide() {
  if (nativeBar()) { applyFrame(); return; }
  // Fullscreen blackout owns visibility — don't reveal/hide underneath it
  // (config reload / preview end during a game would flash Booki over it).
  if (S.fullscreen) return;
  clearTimeout(S.hideTimer);
  S.pinnedReveal = false;
  // smart starts hidden only if we're currently in an app (occluded), so a
  // config reload while working doesn't flash the dock open. edge now starts
  // VISIBLE and then visibly tucks after the grace delay (unless you move onto
  // it) — starting already-hidden read as "the dock never comes out".
  S.hiddenState = hideMode() === "smart" && scene.occluded;
  document.body.classList.toggle("tucked", S.hiddenState);
  applyFrame();
  // Sync the two windows to the starting state (these don't emit, so this won't
  // pin the dock open).
  if (S.hiddenState) dockApi.hideDock(S.cfg.edge);
  else dockApi.revealDock();
  // Keep the poll loop in step with visibility (idle when tucked away).
  if (S.hiddenState) stopPolls();
  else startPolls();
  if (!S.hiddenState && wantsHideNow()) scheduleHide();
}

// Pointer entered the dock area while HIDDEN → reveal (hover trigger only; in
// click mode a hidden dock comes back exclusively from the notch).
export function reveal() {
  if (!S.cfg || nativeBar()) return;
  if ((S.cfg.notchTrigger || "click") === "click") return; // hover trigger only
  // "The pointer just arrived — with that, does the policy want the bar out?"
  // The chain of early-outs this replaced (fullscreen, manual swipe, mode off,
  // occluded-and-not-summoned) is now one lookup that cannot drift from the
  // other two decision points.
  if (decideVisible({ ...visibilityState(), pointerInside: true }) !== true) return;
  clearTimeout(S.hideTimer);
  setHidden(false);
}

// Grace period after leaving the dock; the callback re-checks EVERYTHING so a
// pointer that came back (or an opened menu) simply cancels the hide.
export function scheduleHide() {
  if (nativeBar()) { dockApi.barAsk("done").catch(() => {}); return; }
  if (hideMode() === "off" && !focusTuckWanted() && !scene.away) return;
  clearTimeout(S.hideTimer);
  S.hideTimer = setTimeout(tryTuck, S.cfg.autoHideDelay ?? 650);
}

/** Something around the dock changed. Everything is taken in first and acted
 *  on once, so no step decides from what was true a moment ago. */
export function applyScene(next) {
  if (nativeBar()) return;
  const was = scene;
  scene = { ...scene, ...next };
  // Nothing is over the dock when the desktop itself is in front.
  if (scene.desktop) scene.occluded = false;
  if (scene.fullscreen !== was.fullscreen) onFullscreen(scene.fullscreen);
  if (scene.away !== was.away) tuckChanged(scene.away);
  // Win+D can hide a native window without changing our JS visibility.
  if (scene.desktop && !was.desktop && !S.hiddenState && decideVisible(visibilityState()) === true) dockApi.revealDock().catch(() => {});
  if (scene.desktop !== was.desktop || scene.occluded !== was.occluded) followOcclusion();
}

// Smart-hide: hide to the notch when a window covers the dock's home area and
// reappear when the desktop is clear — measured against a stable rect in Rust.
function followOcclusion() {
  // Going back to work in an app releases a manual swipe-hide: next time the
  // desktop is clear, normal smart behavior resumes.
  if (scene.occluded) S.manualHide = false;
  // These own visibility while they last; occlusion doesn't get a vote.
  if (S.previewing || S.fullscreen || S.draggingFile) return;
  if (hideMode() !== "smart") return;

  const want = decideVisible(visibilityState());
  if (want === null) {
    // Click trigger: the desktop cleared, but a tucked dock waits to be asked.
    clearTimeout(occRevealTimer);
    return;
  }
  if (want) {
    // Back on the desktop → come out, but only once it has STAYED clear for a
    // beat. Switching or moving windows opens transient gaps over the dock's
    // spot, and revealing on those made it pop out "by itself" mid alt-tab.
    clearTimeout(occRevealTimer);
    occRevealTimer = setTimeout(() => {
      if (decideVisible(visibilityState()) !== true) return;
      S.pinnedReveal = false;
      setHidden(false);
    }, SMART_REVEAL_DELAY);
    return;
  }
  clearTimeout(occRevealTimer); // covered again → drop any pending reveal
  // The policy says hide, but the gate still applies: never yank the bar out
  // from under someone using it. The pointer-out handler re-checks.
  if (S.pointerInside || interacting()) return;
  S.pinnedReveal = false;
  setHidden(true);
}

// The notch is now its own small window. Clicking it calls the backend, which
// shows the dock window again and fires `booki://reveal`. This must NOT go
// through reveal() — that helper is the hover-trigger path and bails out in
// click mode, which silently ate the notch click (the dock never came back in
// \u201cal salir\u201d). An explicit summon always reveals, whatever the trigger.
let pinTimer = null;
export function pinOpen() {
  if (nativeBar()) { dockApi.barAsk("out").catch(() => {}); return; }
  if (S.fullscreen) return;
  S.manualHide = false;
  S.pinnedReveal = true;
  S.pinTouched = false;
  clearTimeout(S.hideTimer);
  setHidden(false);
  // Outside clicks pass through the stage window now, so they can't release
  // the pin — instead the pin ends when you visit the dock and leave, with a
  // timeout valve for an accidental summon that's never used.
  clearTimeout(pinTimer);
  pinTimer = setTimeout(() => {
    if (S.pinnedReveal && !S.pinTouched) {
      S.pinnedReveal = false;
      if (wantsHideNow()) scheduleHide();
    }
  }, 8000);
}

// Soft reveal from notch hover: show the dock without stealing focus or pinning
// it open — it can tuck again once the pointer leaves / smart-hide decides.
// Only act when JS still thinks we're tucked; otherwise reveal_dock's emit
// (also used by setHidden / setupAutoHide) would clear pending hide timers.
export function softOpen() {
  if (nativeBar() || S.fullscreen || !S.hiddenState || S.cfg?.notchTrigger !== "hover") return;
  S.manualHide = false;
  clearTimeout(S.hideTimer);
  setHidden(false);
  // Soft reveal is not a pin — if smart-hide still wants us gone, arm the grace
  // hide so we don't sit over the app forever (occlusion won't re-fire if true).
  if (wantsHideNow() && !S.pointerInside) scheduleHide();
}

// Something that keeps the dock away starts or ends: a focus block that asks
// for it, or an app of the person's list in front, whatever the mode
// (Settings > Dock > Exceptions).
function tuckChanged(tuck) {
  if (nativeBar()) return;
  if (tuck) { S.pinnedReveal = false; if (!S.hiddenState) scheduleHide(); }
  else if (S.hiddenState && decideVisible(visibilityState()) === true) setHidden(false);
}
let lastFocusTuck = false;
onFocusDndChange(() => {
  const tuck = focusTuckWanted();
  if (tuck === lastFocusTuck) return;
  lastFocusTuck = tuck;
  tuckChanged(tuck);
});
