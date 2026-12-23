/* What of the window is really there: the painted pill (or toast) takes clicks
   and gets Windows' blur; everything around it belongs to the app behind.
   WebView2 cannot pass clicks through by CSS alone, so the shape is reported to
   Rust, which toggles the window's click-through (same contract as the dock). */
import { dock as dockApi, invoke } from "../api.js";
import { hitSignature, rectFromElement } from "../dock/geometry.js";
import { followFrames, reportMaterial, shapeOf } from "../material.js";
import { N, body, pill, toastEl, toasting } from "./state.js";

let lastSignature = "";
let frame = 0;
let busy = null;
/** Rust draws the notch at rest and needs it back once nothing here is used. */
function tellBusy(toast) {
  const now = toast || N.cardOpen || !!N.drag || N.dragging || N.dropping || body.classList.contains("card-leaving");
  if (now === busy) return;
  busy = now;
  dockApi.notchBusy(now).catch(() => {});
}

function report() {
  const toast = toasting();
  tellBusy(toast);
  const away = !toast && body.classList.contains("away");
  // Windows' blur fills a rectangle pulled in from rounded corners. On the slim
  // tab that inset is a third of the height and split it into two bands, so
  // only the card and the toast are big enough for the real blur.
  const blurred = toast || (body.classList.contains("card") && !body.classList.contains("card-leaving"));
  reportMaterial(document.visibilityState === "hidden" || away || !blurred ? [] : [shapeOf(toast ? toastEl : pill)]);
  // While dragging or reading a message, the whole window stays interactive.
  const all = !!(N.dragging || N.dropping || toast);
  const rect = away ? null : (toast && rectFromElement(toastEl, 2)) || rectFromElement(pill, toast ? 2 : 1);
  const rects = rect ? [rect] : [];
  const signature = hitSignature(rects, all);
  if (signature === lastSignature) return;
  lastSignature = signature;
  invoke("set_notch_hit_rects", { rects, all }).catch(() => {});
}

export function scheduleHitReport() {
  if (!frame) frame = requestAnimationFrame(() => { frame = 0; report(); });
}

/** Follow the shape while its size transition runs. */
export function followMorph(ms = 520) { followFrames(report, ms); }
export const reportNow = report;

// The pill only changes shape through classes, styles and CSS transitions.
window.addEventListener("resize", scheduleHitReport);
document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") scheduleHitReport(); });
new MutationObserver(() => { scheduleHitReport(); followMorph(); }).observe(body, { attributes: true, attributeFilter: ["class", "style"], subtree: true });
for (const event of ["transitionrun", "transitionend", "transitioncancel", "animationstart", "animationend", "animationcancel"]) {
  body.addEventListener(event, (e) => { if (e.target === pill || e.target === toastEl) followMorph(); });
}
