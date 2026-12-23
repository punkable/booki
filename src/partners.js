/* Apps people already use that Booki works with when they are on the PC: Blip
   (sends files to another device) and Hex (writes down what is said). Rust
   finds them and talks to them (partners.rs). */
import { invoke } from "./api.js";

export const PARTNERS = [
  { id: "blip", name: "Blip", glyph: "send", site: "https://blip.net" },
  { id: "hex", name: "Hex", glyph: "mic", site: "https://anoma.ly/hex/windows" },
];
const FRESH_MS = 60000;
const seen = new Map();

/** `{ installed, path }`, looked up at most once a minute. */
export function partner(id, { fresh = false } = {}) {
  const known = seen.get(id);
  if (!fresh && known && Date.now() - known.at < FRESH_MS) return known.asked;
  const entry = { at: Date.now(), now: known?.now, asked: null };
  entry.asked = invoke("partner_status", { id }).then((state) => (entry.now = state || { installed: false, path: null }), () => (entry.now = { installed: false, path: null }));
  seen.set(id, entry);
  return entry.asked;
}
/** The same, as far as it is known already: a menu cannot wait. */
export function partnerNow(id) {
  void partner(id);
  return seen.get(id)?.now || { installed: false, path: null };
}

/** A pin that opens Blip, however it was named. */
export const isBlip = (pin) => pin?.kind === "app" && (/(^|[\\/])blip\.(exe|lnk)$/i.test(pin.path || "") || /^blip$/i.test((pin.name || "").trim()));
export const isHexApp = (name) => /^hex(\.exe)?$/i.test(String(name || "").trim());

export function dictatePin(name) {
  return { id: crypto.randomUUID(), kind: "action", action: "dictate", name, path: "", args: [] };
}
export const isDictate = (pin) => pin?.kind === "action" && pin.action === "dictate";
/** The glyph of a pin that is not a program: Booki's own Settings, or dictation. */
export const actionGlyph = (pin) => (isDictate(pin) ? "mic" : "settings");
