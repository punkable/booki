/* Keeping the window, its clickable parts and Windows' blur in step with what
   is painted. */
import { followFrames, materialTint, setMaterialTint } from "../material.js";
import { paintedLook } from "../system-look.js";
import { applyAll } from "./config-sync.js";
import { dockEl } from "./dom.js";
import { checkScreenChange, reframe } from "./frame.js";
import { MATERIAL_PANELS, reportDockMaterial, reportHitRects, scheduleHitReport } from "./hit-regions.js";
import { invalidateMag } from "./magnify.js";
import { S } from "./state.js";
import { placeUndoToast } from "./undo-toast.js";
import { placeUpdatePill } from "./updates.js";
import { refreshPreviewMarquees } from "./widget-view.js";

// ─────────────────── Window frame (magnify headroom) ───────────────────

// Widgets change size when their data arrives (music title, network rates…) —
// watch the bar's real layout size and re-fit the window whenever it moves, so
// nothing ever gets cut off at the window edge.
if (typeof ResizeObserver !== "undefined") {
  let lastRoW = 0;
  let lastRoH = 0;
  new ResizeObserver(() => {
    placeUpdatePill();
    placeUndoToast();
    const w = dockEl.offsetWidth;
    const h = dockEl.offsetHeight;
    // Ignore 1–3px widget text jitter — only reframe when the bar really grew.
    if (Math.abs(w - lastRoW) < 3 && Math.abs(h - lastRoH) < 3) return;
    lastRoW = w;
    lastRoH = h;
    reframe();
  }).observe(dockEl);
}

let screenChangeTimer = null;
window.addEventListener("resize", () => {
  // The bar's viewport rect (cached for magnify) shifts when the window resizes
  // — re-measure lazily so magnify never maps the pointer against a stale rect.
  invalidateMag();
  requestAnimationFrame(refreshPreviewMarquees);
  // An open menu/flyout grew the window; now that it actually resized, snap it
  // back into place so it's never clipped by the resize lagging behind.
  if (S.pendingReplace) { try { S.pendingReplace(); } catch (_) {} }
  clearTimeout(screenChangeTimer);
  screenChangeTimer = setTimeout(checkScreenChange, 250);
});

// Surfaces move under CSS transitions (reveal, tuck, a flyout opening) that
// fire no mutations mid-flight; follow them frame by frame for their length.
const materialObserver = new MutationObserver(() => followFrames(reportDockMaterial));
materialObserver.observe(document.body, { attributes: true, attributeFilter: ["class"], childList: true });
materialObserver.observe(dockEl, { attributes: true, attributeFilter: ["class", "style"] });

// Refresh on motion boundaries too: a transition can outlast the default
// follow window, and native geometry must resume only after it settles.
for (const event of ["transitionrun", "transitionend", "transitioncancel", "animationstart", "animationend", "animationcancel"]) {
  document.body.addEventListener(event, (e) => {
    if (e.target.matches?.(`.dock, .stack, ${MATERIAL_PANELS}`)) followFrames(reportDockMaterial, 700);
  });
}

matchMedia("(prefers-reduced-transparency: reduce)").addEventListener("change", () => {
  if (!S.cfg) return;
  applyAll();
  reportDockMaterial();
});

matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
  if (!S.cfg) return;
  setMaterialTint(materialTint(paintedLook(S.cfg)));
  reportDockMaterial();
});

// Any open/close/move in the window re-reports (one measurement per frame);
// a slow safety tick self-heals anything the observer can't see.
// Magnify writes transform/z-index every pointer frame — layout slots stay put,
// so ignore style-only mutations on tiles while mag-live is on.
new MutationObserver((mutations) => {
  if (dockEl.classList.contains("mag-live")) {
    const meaningful = mutations.some((m) => {
      if (m.type === "childList") return true;
      const t = m.target;
      const onTile = !!(t && t.classList && t.classList.contains("tile"));
      // A tile's own class/style churn during the wave is the magnify effect
      // itself — the transform, the z-index, and the .focus ring hopping from
      // tile to tile. Reporting on it made this observer race the magnify rAF:
      // each recomputed a different region, so neither one's dedupe held and
      // the dock emitted hit rects twice per frame. magnify() already schedules
      // its own report. Anything NOT on a tile (body edit mode, an opening
      // flyout) still counts.
      if (onTile && (m.attributeName === "class" || m.attributeName === "style")) return false;
      if (m.attributeName === "class" || m.attributeName === "style") return true;
      return false;
    });
    if (!meaningful) return;
  }
  scheduleHitReport();
}).observe(document.body, {
  subtree: true,
  childList: true,
  attributes: true,
  attributeFilter: ["class", "style"],
});
window.addEventListener("resize", scheduleHitReport);
window.addEventListener("resize", placeUndoToast);
setInterval(() => {
  if (!S.hiddenState) reportHitRects();
}, 5000);
