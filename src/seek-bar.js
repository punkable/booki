/* Moving through the song, from the notch card and the Media panel. The bar is
   a slider for the pointer, the keyboard and screen readers when the player
   accepts a new position, and a plain progress bar when it does not. */
import { invoke } from "./api.js";
import { mediaPosition } from "./live-state.js";
import { clockTime } from "./clock-time.js";

const STEP_MS = 5000;

/** Turn `el` (its first child is the fill) into the seek bar.
 *  `media()` is the current reading; `label` names it; `onChange(ms)` hears
 *  where it stands, also while dragging. Returns `{ paint, dragging }`. */
export function seekBar(el, { media, label, onChange = () => {} }) {
  let dragged = null; // where the pointer holds it, in ms
  const enabled = () => !!media()?.can_seek && Number(media()?.duration_ms) > 0;
  const paint = () => {
    const now = media();
    const duration = Number(now?.duration_ms) || 0;
    const at = dragged ?? mediaPosition(now);
    el.hidden = at == null;
    if (at == null) return;
    const active = enabled();
    el.classList.toggle("can-seek", active);
    el.firstElementChild.style.transform = `scaleX(${duration ? at / duration : 0})`;
    el.style.setProperty("--seek", duration ? String(at / duration) : "0");
    el.setAttribute("role", active ? "slider" : "progressbar");
    el.setAttribute("aria-label", label());
    el.setAttribute("aria-valuemin", "0");
    el.setAttribute("aria-valuemax", String(Math.round(duration / 1000)));
    el.setAttribute("aria-valuenow", String(Math.round(at / 1000)));
    el.setAttribute("aria-valuetext", `${clockTime(at)} / ${clockTime(duration)}`);
    if (active) el.tabIndex = 0; else el.removeAttribute("tabindex");
    onChange(at, duration);
  };
  const go = async (ms) => {
    const now = media();
    if (!now) return;
    const before = { position_ms: now.position_ms, fetchedAt: now.fetchedAt };
    // Shown at once; the player's own answer follows as a new reading.
    now.position_ms = ms; now.fetchedAt = Date.now();
    paint();
    const done = await invoke("media_seek", { positionMs: Math.round(ms) }).catch(() => false);
    if (done === false && media() === now) { Object.assign(now, before); paint(); }
  };
  const fromPointer = (event) => {
    const box = el.getBoundingClientRect();
    const fraction = (event.clientX - box.left) / Math.max(1, box.width);
    return Math.max(0, Math.min(1, fraction)) * Number(media().duration_ms);
  };
  el.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || !enabled()) return;
    // Not a click on, or a drag of, whatever the bar sits in.
    event.stopPropagation();
    dragged = fromPointer(event);
    el.classList.add("is-seeking");
    try { el.setPointerCapture(event.pointerId); } catch (_) { /* a synthetic pointer */ }
    paint();
  });
  el.addEventListener("pointermove", (event) => {
    if (dragged == null) return;
    event.stopPropagation();
    if (enabled()) { dragged = fromPointer(event); paint(); }
  });
  const drop = (keep) => (event) => {
    if (dragged == null) return;
    event.stopPropagation();
    const at = dragged;
    dragged = null;
    el.classList.remove("is-seeking");
    if (keep) void go(at); else paint();
  };
  el.addEventListener("pointerup", drop(true));
  el.addEventListener("pointercancel", drop(false));
  el.addEventListener("click", (event) => { if (enabled()) event.stopPropagation(); });
  el.addEventListener("keydown", (event) => {
    if (!enabled()) return;
    const at = mediaPosition(media()), duration = Number(media().duration_ms);
    const next = { ArrowRight: at + STEP_MS, ArrowUp: at + STEP_MS, ArrowLeft: at - STEP_MS, ArrowDown: at - STEP_MS, PageUp: at + STEP_MS * 6, PageDown: at - STEP_MS * 6, Home: 0, End: duration - 1000 }[event.key];
    if (next === undefined) return;
    event.preventDefault(); event.stopPropagation();
    void go(Math.max(0, Math.min(duration, next)));
  });
  return { paint, get dragging() { return dragged != null; } };
}
