/* Click the notch: the dock comes back. Drag it to a screen edge: the dock
   moves there. */
import { invoke } from "../api.js";
import { availH, availW } from "../dock/geometry.js";
import { reduceMotion } from "../dock/motion.js";
import { edgeSpot, nearestEdge } from "../notch-drag.js";
import { N, inTauri, pill, winApi } from "./state.js";
import { closeCard } from "./card.js";
import { paintPresence } from "./presence.js";
import { scheduleHitReport } from "./surface.js";

const START_PX = 6;
let frame = 0;
let position = null;

const place = ({ x, y }) => {
  try { winApi.getCurrentWindow().setPosition(new winApi.LogicalPosition(Math.round(x), Math.round(y))); } catch (_) { /* the window is closing */ }
};

function finish() {
  const drag = N.drag;
  N.drag = null;
  N.dragging = false;
  // A queued move must not fight the settle animation.
  cancelAnimationFrame(frame);
  frame = 0;
  paintPresence();
  scheduleHitReport();
  return drag;
}

pill.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return; // a right click opens the menu instead
  // The window's real size: a vertical notch is tall.
  const w = Math.max(24, Math.round(window.innerWidth || 184));
  const h = Math.max(16, Math.round(window.innerHeight || 26));
  N.dragging = false;
  N.drag = { sx: e.screenX, sy: e.screenY, moved: false, w, h };
  try { pill.setPointerCapture(e.pointerId); } catch (_) { /* a synthetic pointer */ }
  scheduleHitReport();
});

pill.addEventListener("pointermove", (e) => {
  const { drag } = N;
  if (!drag) return;
  if (!drag.moved && Math.hypot(e.screenX - drag.sx, e.screenY - drag.sy) < START_PX) return;
  drag.moved = true;
  N.dragging = true;
  closeCard();
  scheduleHitReport();
  // One window move per frame: each is a call to Rust.
  position = { x: e.screenX - drag.w / 2, y: e.screenY - drag.h / 2 };
  if (frame || !winApi) return;
  frame = requestAnimationFrame(() => { frame = 0; place(position); });
});

pill.addEventListener("pointerup", (e) => {
  const drag = finish();
  if (!drag) return;
  try { pill.releasePointerCapture(e.pointerId); } catch (_) { /* never captured */ }
  if (!drag.moved) { invoke("notch_reveal").catch(() => {}); return; }
  const area = { x: window.screen.availLeft || 0, y: window.screen.availTop || 0, w: availW(inTauri), h: availH(inTauri) };
  const edge = nearestEdge({ x: e.screenX, y: e.screenY }, area);
  // Glide to the edge; Rust then places and sizes the window for it.
  glide({ x: e.screenX - drag.w / 2, y: e.screenY - drag.h / 2 }, edgeSpot(edge, area, drag), 260, () => invoke("set_dock_edge", { edge }));
});
// A cancelled drag (touch, or the window hiding mid-press) gets no pointerup.
for (const event of ["pointercancel", "lostpointercapture"]) pill.addEventListener(event, () => { if (N.drag) finish(); });

function glide(from, to, ms, done) {
  if (!winApi) { done(); return; }
  if (reduceMotion()) { place(to); done(); return; }
  const start = performance.now();
  const step = (now) => {
    const p = Math.min(1, (now - start) / ms);
    const eased = 1 - (1 - p) ** 3;
    place({ x: from.x + (to.x - from.x) * eased, y: from.y + (to.y - from.y) * eased });
    if (p < 1) requestAnimationFrame(step); else done();
  };
  requestAnimationFrame(step);
}
