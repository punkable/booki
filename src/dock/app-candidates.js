/* Shared app identity, matching and sections for Settings and the dock flyout. */
export function norm(s) { return String(s || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase(); }
export function pathKey(path) { return String(path || '').replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase(); }
function nearWord(a, b) {
  if (a.length < 4 || Math.abs(a.length - b.length) > 1) return false;
  let i = 0, j = 0, edits = 0;
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) { i++; j++; continue; }
    if (++edits > 1) return false;
    if (a.length === b.length && a[i] === b[j + 1] && a[i + 1] === b[j]) { i += 2; j += 2; }
    else if (a.length > b.length) i++;
    else if (b.length > a.length) j++;
    else { i++; j++; }
  }
  return edits + (i < a.length || j < b.length ? 1 : 0) <= 1;
}
export function matchScore(name, query) {
  const q = norm(query).trim().slice(0, 128); if (!q) return 1;
  const n = norm(name); if (n.startsWith(q)) return 3;
  const words = n.split(/[\s\-_.]+/).filter(Boolean);
  if (words.some((w) => w.startsWith(q))) return 2;
  if (n.includes(q)) return 1;
  const terms = q.split(/\s+/);
  if (terms.length > 1 && terms.every((term) => words.some((word) => word.startsWith(term)))) return 2;
  if (terms.every((term) => n.includes(term))) return 1;
  if (q.length >= 2 && !q.includes(' ') && words.length > 1 && words.map((word) => word[0]).join('').startsWith(q)) return 2;
  if (terms.every((term) => words.some((word) => word.startsWith(term) || nearWord(term, word)))) return .5;
  return 0;
}
export function baseTitle(path) { return (String(path || '').split(/[\\/]/).pop() || '').replace(/\.(exe|lnk|url|appref-ms)$/i, ''); }
export function appKey(item, identities = {}) {
  const key = identities[item.path] || pathKey(item.path);
  return item.args?.length ? `${key}|${JSON.stringify(item.args)}` : key;
}
export function pinnedKeys(pinned, identities = {}) {
  const keys = new Set();
  const walk = (items) => { for (const item of items || []) { if (item.path) keys.add(appKey(item, identities)); if (item.children) walk(item.children); } };
  walk(pinned); return keys;
}
export function rank(list, query) {
  if (!norm(query).trim()) return [...list];
  return list.map((c) => ({ c, s: Math.max(matchScore(c.name, query), Math.min(2, matchScore(baseTitle(c.path), query))) })).filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || a.c.name.localeCompare(b.c.name)).map((x) => x.c);
}
/** The app list of Rust (app_shelf.rs) for a search, in the sections both add
 * panels show: the most used that are not on the dock, what is open, the rest
 * and Windows' own tools. Each app is in one of them.
 * @param {{ apps: { name: string, path: string, key: string, tool: boolean, open: boolean, used?: number, args?: string[] }[], keys: Record<string, string> }} shelf
 * @param {object[]} pinned @param {string} query @param {{ ignored?: string[] }} options */
export function shelve(shelf, pinned, query = '', { ignored = [] } = {}) {
  const identities = identitiesOf(shelf);
  const keys = pinnedKeys(pinned, identities);
  const hidden = new Set(ignored);
  const rows = shelf.apps.map((app) => ({ ...app, pinned: keys.has(app.key) }));
  const suggested = (app) => app.used != null && !app.pinned && !hidden.has(pathKey(app.path));
  const frequent = rows.filter(suggested).sort((a, b) => a.used - b.used).slice(0, 12);
  const rest = rows.filter((app) => !frequent.includes(app));
  const running = rest.filter((app) => app.open).sort((a, b) => Number(a.pinned) - Number(b.pinned));
  const closed = rest.filter((app) => !app.open);
  return {
    frequent: rank(frequent, query), running: rank(running, query),
    installed: rank(closed.filter((app) => !app.tool), query), utilities: rank(closed.filter((app) => app.tool), query),
  };
}
/** What each path launches, for the apps listed and for the pins. */
export function identitiesOf(shelf) {
  return { ...shelf.keys, ...Object.fromEntries(shelf.apps.map((app) => [app.path, app.key])) };
}
