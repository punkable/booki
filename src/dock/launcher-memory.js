/* The launcher learns what each person means by a few letters: what they open
   after typing "c" comes first the next time, like Start. Kept on this PC, by
   path, and cleared with the rest of the usage history. */
import { pathKey } from "./app-candidates.js";

const KEY = "booki.launcherPicks";
const LETTERS = 12;
const QUERIES = 300;
const PER_QUERY = 4;

/** The identity of a result: the same app is one, opened or not. */
export function pickKey(entry) {
  return entry.kind === "action" ? `a:${entry.id}` : entry.kind === "window" ? `w:${entry.hwnd}` : pathKey(entry.path);
}

/** How much earlier a result goes for this query. Twice is a habit: enough to
 *  pass a better-looking match; once only settles a tie. */
export function learned(picks, query, key) {
  const times = picks[query]?.[key] || 0;
  return times ? Math.min(24, 4 + times * 7) : 0;
}

/** Picks after choosing `key` for `query`; shorter beginnings learn it too. */
export function remember(picks, query, key) {
  if (!query || !key || key.startsWith("w:")) return picks;
  const next = { ...picks };
  const letters = [...query].slice(0, LETTERS);
  for (let n = 1; n <= letters.length; n++) {
    const part = letters.slice(0, n).join("").trim();
    const known = { ...next[part] };
    // What is chosen now gains; what used to be chosen fades.
    for (const other of Object.keys(known)) if (other !== key) known[other] -= 0.5;
    known[key] = Math.min(6, (known[key] || 0) + (n === letters.length ? 1 : 0.5));
    delete next[part]; // the newest go last
    next[part] = Object.fromEntries(Object.entries(known).filter(([, times]) => times > 0).sort((a, b) => b[1] - a[1]).slice(0, PER_QUERY));
  }
  const all = Object.keys(next);
  for (const old of all.slice(0, Math.max(0, all.length - QUERIES))) delete next[old];
  return next;
}

export const launcherMemory = {
  read() {
    try { const picks = JSON.parse(localStorage.getItem(KEY)); return picks && typeof picks === "object" ? picks : {}; } catch (_) { return {}; }
  },
  learn(query, key) {
    try { localStorage.setItem(KEY, JSON.stringify(remember(this.read(), query, key))); } catch (_) { /* storage off: it just does not learn */ }
  },
  clear() { try { localStorage.removeItem(KEY); } catch (_) { /* nothing kept */ } },
};
