/* The pointer, the wheel and the keyboard on the bar itself. */
import { openPath } from "./open-path.js";
import { dock as dockApi } from "../api.js";
import { WIDGET_VARIANTS } from "../widgets-meta.js";
import { captureHeld, dismissAfterCaptureCheck } from "./capture-session.js";
import { adjustVolumeFromWheel, queueVolumeSet } from "./cards/media.js";
import { persist } from "./config-sync.js";
import { isTextEditor } from "./context-menu.js";
import { closestSel, dockEl } from "./dom.js";
import { endEdgeMove, enterEdgeMove, updateEdgePreview } from "./edge-move.js";
import { cancelDrag, exitEdit } from "./edit-reorder.js";
import { findPinnedById, isVertical } from "./helpers.js";
import { launch, launchModifiers } from "./launch.js";
import { edgeAutoScroll, magnify, magPointer, resetMagnify, stopEdgeScroll } from "./magnify.js";
import { closeMenu } from "./menu-core.js";
import { openBackgroundMenu, openMenu, openPanelItemMenu } from "./menus.js";
import { reduceMotion } from "./motion.js";
import { removeItem } from "./pin-ops.js";
import { S } from "./state.js";

// Double-click the empty bar → open Settings (quick, intuitive).
dockEl.addEventListener("dblclick", (e) => {
  const tile = closestSel(e.target, ".tile");
  if (!tile) {
    dockApi.openSettings(); // double-click the empty bar → Settings
    return;
  }
  // Widgets are used from their tile; configuration is an explicit context action.
});

// Middle-click works like the taskbar: an app opens a new instance and a
// folder opens a new Explorer window. Ctrl+middle-click opens the location.
dockEl.addEventListener("auxclick", (e) => {
  if (e.button !== 1) return;
  const tile = closestSel(e.target, ".tile");
  if (!tile || !tile.dataset.id) return;
  const item = S.cfg.pinned.find((p) => p.id === tile.dataset.id);
  if (!item || !item.path || (item.kind !== "app" && item.kind !== "folder")) return;
  e.preventDefault();
  if (e.ctrlKey || e.metaKey) dockApi.openLocation(item.path);
  else if (item.kind === "app") launch(tile, item, { newInstance: true });
  else openPath(item);
});

dockEl.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || closestSel(e.target, ".tile")) return;
  S.edgeMove = {
    x: e.screenX, y: e.screenY, active: false, ready: false,
    lastX: e.clientX, lastY: e.clientY, target: S.cfg.edge,
  };
  try { dockEl.setPointerCapture(e.pointerId); } catch (_) {}
});
window.addEventListener("pointermove", (e) => {
  if (!S.edgeMove) return;
  S.edgeMove.lastX = e.clientX;
  S.edgeMove.lastY = e.clientY;
  if (!S.edgeMove.active) {
    const dx = e.screenX - S.edgeMove.x;
    const dy = e.screenY - S.edgeMove.y;
    if (Math.hypot(dx, dy) < 20) return; // small threshold → forgiving, not rigid
    S.edgeMove.active = true;
    enterEdgeMove();
    return;
  }
  updateEdgePreview(e.clientX, e.clientY);
});
window.addEventListener("pointerup", () => { if (S.edgeMove) endEdgeMove(true).catch(() => {}); });
window.addEventListener("pointercancel", () => { if (S.edgeMove) endEdgeMove(false).catch(() => {}); });
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && S.edgeMove) endEdgeMove(false).catch(() => {});
});

// Ctrl + wheel over a widget → cycle its visual style. Not the wheel alone:
// scrolling past the dock used to restyle and save whatever was under it.
let wheelSaveTimer = null;
dockEl.addEventListener(
  "wheel",
  (e) => {
    // In overflow (scroll) mode the wheel always pans the bar so crowded docks
    // stay reachable. Hold Alt to keep widget-specific wheel gestures.
    if (document.body.classList.contains("dock-overflow") && !e.altKey) {
      e.preventDefault();
      const amt = (e.deltaY || e.deltaX) * 1.2;
      dockEl.scrollBy({ [isVertical() ? "top" : "left"]: amt, behavior: reduceMotion() ? "instant" : "smooth" });
      return;
    }
    const w = closestSel(e.target, ".tile.widget");
    if (!w) return;
    const item = findPinnedById(w.dataset.id);
    if (!item) return;
    e.preventDefault(); // also keeps Ctrl + wheel from zooming the page
    if (w.dataset.widget === "media" && item.style?.scrollVolume) {
      adjustVolumeFromWheel(e.deltaY || e.deltaX, w);
      return;
    }
    // The volume card is the exception: scrolling it changes the volume
    // (the natural gesture), not the visual variant.
    if (w.dataset.widget === "volume") {
      // Read the settled value (dataset.v), not the tween's mid-animation text.
      const vEl = w.querySelector(".w-ring-num");
      const cur = Number(vEl.dataset.v) || parseInt(vEl.textContent, 10) || 0;
      const step = Math.max(1, Math.min(10, Number(item.style?.volumeStep) || 3));
      const next = Math.max(0, Math.min(100, cur + ((e.deltaY || e.deltaX) > 0 ? -step : step)));
      queueVolumeSet(next);
      return;
    }
    if (!e.ctrlKey) return;
    const cur = (item.style && item.style.variant) || "glass";
    const i = WIDGET_VARIANTS.indexOf(cur);
    const step = e.deltaY > 0 ? 1 : WIDGET_VARIANTS.length - 1;
    const next = WIDGET_VARIANTS[(i + step) % WIDGET_VARIANTS.length];
    item.style = { ...(item.style || {}), variant: next };
    w.dataset.variant = next;
    clearTimeout(wheelSaveTimer);
    wheelSaveTimer = setTimeout(() => { persist(); }, 350);
  },
  { passive: false }
);

dockEl.addEventListener("pointermove", (e) => {
  // Always keep the freshest pointer position; coalesce to one magnify per frame
  // so it runs exactly at the display's refresh (crisp at 60/120/144Hz alike).
  magPointer.x = e.clientX;
  magPointer.y = e.clientY;
  if (captureHeld()) return;
  if (S.edgeMove) return; // moving the whole dock to another edge — no magnify
  if (document.body.classList.contains("dock-overflow")) { edgeAutoScroll(); return; }
  // magnify() only records the target; its own frame loop paints at the
  // display's refresh and reads the freshest pointer position.
  magnify(magPointer.x, magPointer.y);
});
// High-rate mice report positions between frames. pointerrawupdate delivers
// them without waiting for the frame's coalesced pointermove, so the wave
// uses where the pointer is now, not where it was a few milliseconds ago.
if ("onpointerrawupdate" in window) dockEl.addEventListener("pointerrawupdate", (e) => {
  magPointer.x = e.clientX;
  magPointer.y = e.clientY;
});
dockEl.addEventListener("pointerleave", () => {
  stopEdgeScroll();
  dismissAfterCaptureCheck(() => { if (!dockEl.matches(":hover")) resetMagnify(); });
});

window.addEventListener("pointercancel", cancelDrag);

/* Keyboard activation.
 *
 * Every tile is a real <button>, so it takes focus and Tab walks the bar
 * correctly — but launching was wired only to pointerdown/pointerup. Enter and
 * Space synthesise a click with no pointer events behind it, so nothing
 * happened: you could tab through the entire dock without being able to open a
 * single thing. Handled here rather than on each tile so it covers whatever
 * render() built, including tiles inside an open group.
 */
dockEl.addEventListener("keydown", (e) => {
  const tile = closestSel(e.target, ".tile");
  if (!tile || !tile.dataset.id) return;
  // The playback buttons inside a tile keep their own Enter and Space.
  if (closestSel(e.target, ".w-ctl")) return;
  const item = findPinnedById(tile.dataset.id);
  if (!item || item.kind === "separator") return;

  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault(); // Space would otherwise scroll the bar
    if (S.editMode) exitEdit();
    else launch(tile, item, launchModifiers(e));
    return;
  }
  // The remove badge is mouse-only (it sits inside the tile button), so in
  // edit mode Delete or Backspace removes the focused tile; the undo toast
  // brings it back.
  if (S.editMode && (e.key === "Delete" || e.key === "Backspace")) {
    e.preventDefault();
    removeItem(item.id);
    return;
  }
  // The menu key and Shift+F10 are what a keyboard user presses for a context
  // menu; without them the right-click actions (rename, remove, change icon)
  // are unreachable without a mouse.
  if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
    e.preventDefault();
    const r = tile.getBoundingClientRect();
    openMenu(
      { clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, preventDefault() {}, stopPropagation() {} },
      item
    );
  }
});

// Right-click on the bar's empty space (tiles stopPropagation their own menu).
dockEl.addEventListener("contextmenu", openBackgroundMenu);
document.addEventListener("contextmenu", (e) => {
  if (isTextEditor(e.target)) return;
  e.preventDefault();
  if (closestSel(e.target, "#ctx-menu")) return;
  if (closestSel(e.target, ".productivity-panel, .note-editor")) {
    const card = closestSel(e.target, ".reading-card");
    if (card) openPanelItemMenu(e, card); else closeMenu();
    return;
  }
  const item = closestSel(e.target, "#stack") && findPinnedById(S.stackItemId);
  if (item) openMenu(e, item); else openBackgroundMenu(e);
});
