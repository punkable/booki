/* Slow native readings shared by the dock cards and their panels. */
import { dock as api } from "../api.js";
import { aiState, appUpdatesState, devicesState } from "../live-state.js";

/* Rust follows these and announces what changes, so a card or a panel is
   painted with what is known. `fresh` asks for the last answer, which Rust
   renews when it is old; `refresh` (the button) has it look again now. */
const shared = (state, ask, fresh = () => state.settle(ask(false))) => {
  let at = 0;
  state.watch(() => { at = Date.now(); });
  return {
    subscribe: state.subscribe,
    fresh,
    refresh: () => state.settle(ask(true)),
    get last() { return state.value ?? undefined; },
    get checkedAt() { return at; },
  };
};
/** Batteries of the devices: what is known, as asking wakes a mouse up. */
export const deviceReading = shared(devicesState, (again) => api.deviceBatteries(again).then((list) => list || []),
  () => (devicesState.value === undefined ? devicesState.refresh() : Promise.resolve(devicesState.value)));
/** What is spent of each AI plan. */
export const aiReading = shared(aiState, (again) => api.aiUsage(again).then((list) => list || []));
/** Apps with an update. Rejects when winget is not on this PC. */
export const updatesReading = shared(appUpdatesState, (again) => api.appUpdates(again));

/** Token counts in a compact form: 820, 12 K, 1.2 M, 3.4 B. */
export function tokenText(n) {
  n = Math.max(0, Number(n) || 0);
  for (const [size, unit] of [[1e9, "B"], [1e6, "M"], [1e3, "K"]]) {
    if (n >= size) { const v = n / size; return `${v < 10 ? v.toFixed(1).replace(/\.0$/, "") : Math.round(v)} ${unit}`; }
  }
  return String(Math.round(n));
}

/* One meaning per color everywhere: good, fair, low, critical (blinks). */
export function batteryTone(level, charging = false) {
  if (charging) return "charging";
  return level <= 10 ? "critical" : level <= 20 ? "low" : level <= 50 ? "fair" : "good";
}
/* Usage runs the other way: the more of the limit is spent, the warmer. */
export function usageTone(percent) {
  return percent >= 95 ? "critical" : percent >= 80 ? "low" : percent >= 50 ? "fair" : "good";
}
export const TONE_COLORS = { good: "#30a46c", fair: "#f5a524", low: "#e5484d", critical: "#e5484d", charging: "#30a46c" };
/** The updates still on offer: a dismissed one ("id@version") stays hidden
 *  until a newer version of that package appears. */
export function shownUpdates(list, ignored = []) {
  if (!Array.isArray(list)) return list;
  const skip = new Set(Array.isArray(ignored) ? ignored : []);
  return list.filter((u) => !skip.has(`${u.id}@${u.available}`));
}

// Brand words that say nothing on a small card: "SteelSeries Arctis Nova 7"
// reads as "Arctis Nova 7", "Logitech G502 X" as "G502 X".
const BRANDS = /^(logitech|logi|steelseries|razer|corsair|hyperx|sony|microsoft|apple|bose|jbl|samsung|sennheiser|jabra|asus|rog|msi|xbox|beats|anker|soundcore|keychron|nzxt|turtle beach)\s+/i;
/** A device's short name for its own card. */
export function shortDeviceName(name, max = 14) {
  const plain = String(name || "").replace(BRANDS, "").replace(/\s*\((?:bluetooth|wireless|usb)\)$/i, "").trim() || String(name || "");
  return plain.length > max ? `${plain.slice(0, max - 1).trimEnd()}…` : plain;
}

/** Prefer an exact model. Never silently substitute another device by kind. */
export function matchDevice(list, name, kind) {
  if (!Array.isArray(list) || !name) return null;
  const model = value => shortDeviceName(value, 200).toLowerCase()
    .normalize("NFKC").replace(/(?:\s+(?:wireless|lightspeed|bluetooth|usb|keyboard|headset|mouse))+$/i, "")
    .replace(/[^\p{L}\p{N}]+/gu, "");
  const candidates = list.filter(d => !kind || kind === "other" || !d.kind || d.kind === "other" || d.kind === kind);
  const exact = candidates.filter(d => d.name === name);
  if (exact.length) return exact.length === 1 ? exact[0] : null;
  const wanted = model(name);
  const matching = candidates.filter(d => wanted && model(d.name) === wanted);
  return matching.length === 1 ? matching[0] : null;
}
