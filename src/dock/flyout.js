/* The one flyout of the dock (#stack): folders, groups, the clipboard, "add"
   and the launcher all fill the same panel. Here is what they share: where it
   goes, how it opens and closes, and what is cleaned up with it. */
import { placeBesideBar, transformOrigin } from "./placement.js";
import { S } from "./state.js";
import { isVertical } from "./helpers.js";
import { dockEl, stackEl } from "./dom.js";
import { applyFrame, reframe } from "./frame.js";
import { reportDockMaterial } from "./hit-regions.js";
import { followFrames } from "../material.js";
import { cacheWidgetEls } from "./cards/registry.js";
import { syncPolls } from "./live-widgets.js";
import { scheduleHide } from "./autohide.js";

// Anchors #stack to a tile's real POSITION (not its size — that ignores the
// anchored-side padding and sits the flyout ON TOP of the bar's first row).
export function placeStackNear(tileEl) {
  const bar = dockEl.getBoundingClientRect();
  const anchor = tileEl.getBoundingClientRect();
  const gap = 6;
  const pad = 8;
  const edge = S.cfg.edge || "bottom";
  const availableHeight = isVertical() ? window.innerHeight - pad * 2
    : edge === "top" ? window.innerHeight - bar.bottom - gap - pad : bar.top - gap - pad;
  const availableWidth = !isVertical() ? window.innerWidth - pad * 2
    : edge === "left" ? window.innerWidth - bar.right - gap - pad : bar.left - gap - pad;
  // Leave the header/close action visible and scroll the contents. On a
  // small stage the old fixed-height panel started above the viewport.
  stackEl.style.maxHeight = `${Math.max(1, Math.min(stackEl.matches(".group-stack, .folder-stack") ? 520 : Infinity, window.innerHeight - pad * 2, Math.max(160, availableHeight)))}px`;
  stackEl.style.maxWidth = `${Math.max(1, Math.min(window.innerWidth - pad * 2, Math.max(240, availableWidth)))}px`;
  const box = { width: stackEl.offsetWidth, height: stackEl.offsetHeight };
  const { left, top } = placeBesideBar({
    bar, box, edge, viewport: { width: window.innerWidth, height: window.innerHeight },
    along: isVertical() ? anchor.top + anchor.height / 2 : anchor.left + anchor.width / 2,
    gap, pad, inside: dockEl.getBoundingClientRect(),
  });
  stackEl.style.right = stackEl.style.bottom = "";
  stackEl.style.left = `${left}px`;
  stackEl.style.top = `${top}px`;
  const origin = transformOrigin({ left, top, ...box }, anchor.left + anchor.width / 2, anchor.top + anchor.height / 2);
  stackEl.style.transformOrigin = `${origin.x}px ${origin.y}px`;
}

/** Drop a group's colour so the next flyout (clipboard, add, launcher)
    doesn't inherit it. */
export function clearStackTint() {
  stackEl.style.removeProperty("--group-color");
  stackEl.classList.remove("tinted");
}

let cleanup = null;
/** Run `fn` when the flyout showing now closes. */
export function onFlyoutClose(fn) { cleanup = fn; }

/** Let go of what the open flyout holds, to draw it again without closing it. */
export function emptyFlyout() {
  clearTimeout(S.clipSearchTimer);
  S.clipSearchTimer = null;
  cleanup?.();
  cleanup = null;
  S.stackRefreshPins = null;
  S.stackItemId = null;
  S.stackOpen = false;
}

/** Show what was put in the flyout, beside `near` (the bar when it is gone).
 *  `stay`: it was already there, so it makes no entrance. */
export function showFlyout(near, { focus, stay = false } = {}) {
  const place = () => placeStackNear(near?.isConnected ? near : dockEl);
  S.stackOpen = true;
  document.body.classList.add("stack-open");
  // Grow the window before the panel becomes visible, or it opens clipped.
  applyFrame();
  S.pendingReplace = place; // again if the screen changes size
  if (stay) { place(); followFrames(reportDockMaterial); return () => requestAnimationFrame(place); }
  requestAnimationFrame(() => {
    place();
    requestAnimationFrame(() => {
      stackEl.classList.add("open", "just-opened");
      followFrames(reportDockMaterial);
      clearTimeout(stackEl._justOpenedTimer);
      stackEl._justOpenedTimer = setTimeout(() => stackEl.classList.remove("just-opened"), 520);
      focus?.();
    });
  });
  return () => requestAnimationFrame(place);
}

let stackCloseTimer = null;
export function closeStack() {
  if (!S.stackOpen) return;
  const restoreFocus = S.stackItemId && stackEl.contains(document.activeElement);
  const opener = restoreFocus && dockEl.querySelector(`.tile[data-id="${CSS.escape(S.stackItemId)}"]`);
  emptyFlyout();
  S.pendingReplace = null;
  document.body.classList.remove("stack-open");
  stackEl.classList.remove("open", "just-opened", "add-mode", "launcher-mode", "group-stack", "folder-stack", "clipboard-stack");
  delete stackEl.dataset.id;
  if (opener) opener.focus({ preventScroll: true });
  reportDockMaterial(); // its blur goes with it, before the window shrinks
  cacheWidgetEls();
  syncPolls({ repaint: false });
  clearTimeout(stackCloseTimer);
  stackCloseTimer = setTimeout(reframe, 200);
  // After closing, allow smart-hide to re-evaluate (flyout was blocking tuck).
  scheduleHide();
}
