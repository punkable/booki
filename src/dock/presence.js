/* Whether the pointer is on the dock, and the gestures that bring it out. */
import { dock as dockApi, onHotEdge, onNotchMenu, onReveal, onSoftReveal } from "../api.js";
import { pinOpen, reveal, scheduleHide, softOpen, wantsHideNow } from "./autohide.js";
import { closestSel, dockEl } from "./dom.js";
import { pointInLiveHitArea } from "./hit-regions.js";
import { onDisplayPower } from "./live-widgets.js";
import { openBackgroundMenu } from "./menus.js";
import { nativeBar } from "./native-bar.js";
import { S } from "./state.js";

// Track pointer presence at the WINDOW level (bar + its transparent pad):
// relatedTarget === null means the pointer truly entered/left the window,
// not just moved between elements inside it.
window.addEventListener("pointerover", (e) => {
  if (e.relatedTarget) return;
  if (!pointInLiveHitArea(e.clientX, e.clientY)) {
    S.pointerInside = false;
    return;
  }
  S.pointerInside = true;
  if (S.pinnedReveal) S.pinTouched = true; // the summon got used
  // A visible dock never counts down while you're on it — any trigger mode.
  if (!S.hiddenState) clearTimeout(S.hideTimer);
});
window.addEventListener("pointerout", (e) => {
  if (e.relatedTarget) return;
  S.pointerInside = false;
  // A used pin ends when you leave — the dock goes back to normal hiding.
  if (S.pinnedReveal && S.pinTouched) S.pinnedReveal = false;
  // Leaving is the moment a wanted hide (edge mode, or smart while covered)
  // actually happens — after the grace delay.
  if (!S.hiddenState && wantsHideNow()) scheduleHide();
});

// The backend cursor watcher is the source of truth for "is the pointer on
// the dock" once the window can go click-through — DOM enter/leave events
// stop arriving the moment the window starts ignoring the mouse.
if (dockApi.onCursorInside)
  dockApi.onCursorInside((v) => {
    if (v === S.pointerInside) return;
    S.pointerInside = v;
    if (v) {
      if (S.displayOff) onDisplayPower(true); // a pointer on the dock means the screen is on
      if (S.pinnedReveal) S.pinTouched = true;
      if (!S.hiddenState) clearTimeout(S.hideTimer);
    } else {
      if (S.pinnedReveal && S.pinTouched) S.pinnedReveal = false;
      if (!S.hiddenState && wantsHideNow()) scheduleHide();
    }
  });

document.body.addEventListener("pointerenter", reveal);
dockEl.addEventListener("pointerenter", reveal);
dockEl.addEventListener("pointerleave", () => { if (wantsHideNow()) scheduleHide(); });

onReveal(pinOpen);

// Right-click on the notch: it already brought the dock back (pinned open);
// once the bar is in place, open the dock's own menu over its middle.
onNotchMenu(() => setTimeout(() => {
  if (nativeBar()) return; // it asks for the menu itself
  const bar = dockEl.getBoundingClientRect();
  const x = bar.left + bar.width / 2;
  const y = bar.top + bar.height / 2;
  openBackgroundMenu({ clientX: x, clientY: y, preventDefault() {}, stopPropagation() {} });
}, 160));

onSoftReveal(softOpen);

// Hot edge: the cursor was pushed against the dock's screen edge — an explicit
// "come out" gesture, treated exactly like clicking the notch.
onHotEdge(() => {
  if (S.fullscreen || !S.hiddenState || S.cfg?.notchTrigger !== "hover") return;
  pinOpen();
});

// Clicking anywhere outside the dock releases a pinned reveal and lets the dock
// tuck back into the notch (when the mode wants it hidden).
window.addEventListener("pointerdown", (e) => {
  if (!S.pinnedReveal) return;
  if (closestSel(e.target, "#dock")) return;
  S.pinnedReveal = false;
  scheduleHide();
});
