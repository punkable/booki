/* Focus ⇄ Windows "Do not disturb", as the dock shows it.

   Rust (focus.rs) switches Do not disturb with the running block and shows the
   notification when it ends. Here is only what the interface needs to know:
   whether a block runs, whether the dock should stay tucked, and whether
   Windows is holding notifications, whoever turned that on. */
import { dndState } from "../live-state.js";

const MAX_DELAY = 2 ** 31 - 1;
let lastPinned = [];
let windowsDnd = null; // last known Windows state (null = unknown)
let endTimer = null;
const listeners = new Set();

function focusPins(items = [], out = []) {
  for (const item of items || []) {
    if (item.kind === "widget" && item.widget === "focus") out.push(item);
    if (item.children) focusPins(item.children, out);
  }
  return out;
}

/** Pure: what the running focus blocks want right now. */
export function focusSession(pinned, now = Date.now()) {
  const running = focusPins(pinned).filter((item) => Number(item.style?.endsAt) > now);
  return {
    running: running.length > 0,
    tuck: running.some((item) => !!item.style?.tuckDuringFocus),
    endsAt: running.reduce((min, item) => Math.min(min, Number(item.style.endsAt)), Infinity),
  };
}

export const isFocusing = () => focusSession(lastPinned).running;
export const focusTuckWanted = () => focusSession(lastPinned).tuck;
export const dndActive = () => windowsDnd === true;
/** Repaint hooks (the Focus card, held notices, the tuck policy). */
export function onFocusDndChange(fn) { listeners.add(fn); return () => listeners.delete(fn); }
function changed() { for (const fn of listeners) { try { fn(); } catch (_) { /* a listener never breaks the others */ } } }

dndState.subscribe((on) => {
  // A failed read does not mean the quiet ended.
  if (typeof on !== "boolean" || on === windowsDnd) return;
  windowsDnd = on;
  changed();
});

/** Follow the pinned focus timers; listeners hear when a block starts or ends. */
export function syncFocus(pinned = lastPinned) {
  lastPinned = pinned || [];
  clearTimeout(endTimer);
  const { endsAt } = focusSession(lastPinned);
  if (Number.isFinite(endsAt)) {
    const delay = endsAt - Date.now();
    if (delay > 0 && delay <= MAX_DELAY) endTimer = setTimeout(() => syncFocus(), delay + 5);
  }
  changed();
}

/** Ask Windows right now, before deciding whether a notice may show. A failed
 *  read keeps what was known. */
export const checkDnd = () => dndState.refresh().catch(() => {});
