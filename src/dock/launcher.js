/* The quick launcher: a search box over the dock that opens any app, pinned
 * item, window or file, does things by name and works out sums.
 *
 * launcherResults() is pure (tested without a browser); buildLauncher() only
 * draws and wires events. Everything that touches the backend arrives
 * through `deps`, like the add panel it shares its look with.
 */
import { learned, pickKey } from "./launcher-memory.js";
import { icon } from "../icons.js";
import { pinFallback } from "../pin-fallback.js";
import { baseTitle, matchScore, norm, pathKey } from "./app-candidates.js";
import { answer } from "./calc.js";

const LIMIT = 8;
// Windows' index is asked once the typing pauses, and only for real words.
const FILE_LETTERS = 3;
const FILE_PAUSE_MS = 160;

/** Other names for an action ("lock", "bloquear"): a whole word has to begin
 *  with what was typed, so two letters do not bring everything up. */
function wordScore(keywords, q) {
  return keywords && q.length > 2 && norm(keywords).split(" ").some((word) => word.startsWith(q)) ? 2 : 0;
}

/**
 * Ranked results for a query. Each result is
 * `{ kind: "window"|"pin"|"app", name, path, args, hwnd?, folder? }`.
 * An empty query lists what is most likely wanted: pinned items and the apps
 * used most. A typed query searches everything, preferring name prefixes,
 * then what the person put on the dock or uses most, then open windows. Launchers are listed once per
 * path, and carry `hwnd` when the app already has a window.
 */
export function launcherResults({ pinned = [], installed = [], frequent = [], windows = [], actions = [], picks = null }, query, limit = LIMIT) {
  const q = norm(query).trim();
  const out = new Map();
  const add = (entry, bonus) => {
    const score = q ? Math.max(matchScore(entry.name, q), Math.min(2, matchScore(baseTitle(entry.path), q)), wordScore(entry.keywords, q)) : 1;
    if (!score || (!entry.path && entry.kind !== "action")) return;
    const key = pickKey(entry);
    const total = score * 10 + bonus + (q && picks ? learned(picks, q, key) : 0);
    const prev = out.get(key);
    if (!prev || prev.total < total) out.set(key, { ...entry, total });
  };
  const flat = [];
  const walk = (items) => { for (const item of items || []) { if (item.kind === "group") walk(item.children); else flat.push(item); } };
  walk(pinned);
  for (const item of flat) {
    if (item.kind !== "app" && item.kind !== "folder") continue;
    add({ kind: "pin", name: item.name || baseTitle(item.path), path: item.path, args: item.args || [], folder: item.kind === "folder" }, 12);
  }
  frequent.forEach((app, i) => add({ kind: "app", name: app.name, path: app.path, args: app.args || [] }, 9 - Math.min(6, i / 2)));
  // Open windows lead, typed or not: like Start, the first thing offered is
  // what you were just using.
  // Without a query, an app already listed (pinned or frequent) is not
  // repeated as a window: its row switches to that window anyway.
  for (const w of windows) {
    if (!w.exe || !w.title) continue;
    if (!q && out.has(pathKey(w.exe))) continue;
    add({ kind: "window", name: w.title, path: w.exe, args: [], hwnd: w.hwnd }, q ? 5 : 13);
  }
  if (q) {
    // One or two letters are someone reaching for an app, not for an action.
    for (const action of actions) add({ ...action, kind: "action" }, q.length < 3 ? -8 : 3);
    for (const group of installed) for (const item of group.items || []) {
      if (!item.is_dir) add({ kind: "app", name: item.name, path: item.path, args: item.args || [] }, 0);
    }
  }
  // An app that is already open carries its first window, so opening it can
  // switch there (when "focus if running" is on) instead of a second copy.
  const openByPath = new Map();
  for (const w of windows) if (w.exe && !openByPath.has(pathKey(w.exe))) openByPath.set(pathKey(w.exe), w.hwnd);
  return [...out.values()]
    .sort((a, b) => b.total - a.total || (q ? a.name.localeCompare(b.name) : 0))
    .slice(0, limit)
    .map(({ total: _total, ...rest }) => {
      if (rest.kind === "action" || rest.kind === "window" || rest.folder) return rest;
      const hwnd = openByPath.get(pathKey(rest.path));
      return hwnd ? { ...rest, hwnd } : rest;
    });
}

/**
 * Draw the launcher into `root` and wire it.
 * @param {HTMLElement} root
 * @param {object} deps
 * @param {(key: string) => string} deps.t
 * @param {() => object[]} deps.pinned
 * @param {() => Promise<object[]>} deps.listWindows
 * @param {() => Promise<object[]>} deps.listInstalled
 * @param {() => Promise<object[]>} deps.listFrequent
 * @param {() => Promise<object[]>} deps.listActions  things to do by name
 * @param {(query: string) => Promise<object[]>} deps.searchFiles
 * @param {(path: string) => Promise<string|null>} deps.appIcon
 * @param {(path: string) => Promise<string|null>} deps.fileIcon
 * @param {(text: string) => Promise<unknown>} deps.copy
 * @param {boolean} deps.switchesToOpen  opening an open app goes to its window
 * @param {(entry: object, how?: { reveal?: boolean }) => void} deps.open
 * @param {() => void} deps.close
 * @param {() => void} deps.relayout
 */
export function buildLauncher(root, deps) {
  const { t } = deps;
  const picks = deps.memory?.read() || null;
  let data = { pinned: deps.pinned(), installed: [], frequent: [], windows: [], actions: [], picks };
  let files = { query: "", list: [] };
  let filesTimer = 0;
  let results = [];
  let active = 0;
  let disposed = false;
  let loaded = false;

  root.innerHTML = "";
  const head = el("div", "stack-head add-head");
  const searchWrap = el("label", "add-search");
  searchWrap.innerHTML = icon("search");
  const search = el("input");
  search.type = "search";
  search.placeholder = t("launcher.placeholder");
  search.setAttribute("aria-label", t("launcher.placeholder"));
  search.setAttribute("role", "combobox");
  search.setAttribute("aria-expanded", "true");
  search.setAttribute("aria-controls", "launcher-results");
  search.autocomplete = "off";
  searchWrap.appendChild(search);
  const close = el("button", "stack-close");
  close.type = "button";
  close.title = t("stack.close");
  close.setAttribute("aria-label", t("stack.close"));
  close.innerHTML = icon("x");
  close.addEventListener("click", () => deps.close());
  head.append(searchWrap, close);

  const body = el("div", "add-body launcher-body");
  body.id = "launcher-results";
  body.setAttribute("role", "listbox");
  body.setAttribute("aria-label", t("launcher.title"));
  const hint = el("div", "launcher-hint");
  hint.textContent = t("launcher.hint");
  root.append(head, body, hint);

  search.addEventListener("input", () => { active = 0; draw(); lookForFiles(); });
  search.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!results.length) return;
      active = (active + (e.key === "ArrowDown" ? 1 : -1) + results.length) % results.length;
      markActive();
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (results[active]) choose(results[active], e.ctrlKey);
    } else if (e.key === "Escape") {
      e.preventDefault();
      deps.close();
    }
  });

  function markActive() {
    [...body.querySelectorAll(".launcher-row")].forEach((row, i) => {
      row.classList.toggle("active", i === active);
      row.setAttribute("aria-selected", String(i === active));
      if (i === active) { row.scrollIntoView({ block: "nearest" }); search.setAttribute("aria-activedescendant", row.id); }
    });
  }

  /** Files arrive later and go last, so nothing moves under the selection. */
  function lookForFiles() {
    clearTimeout(filesTimer);
    const query = search.value.trim();
    if (query.replace(/\s/g, "").length < FILE_LETTERS || answer(query, deps.lang)) return;
    filesTimer = setTimeout(async () => {
      const list = await deps.searchFiles(query).catch(() => []);
      if (disposed || search.value.trim() !== query) return;
      files = { query, list: (Array.isArray(list) ? list : []).map((file) => ({ kind: "file", name: file.name, path: file.path, place: file.place, folder: file.is_dir })) };
      if (files.list.length) draw();
    }, FILE_PAUSE_MS);
  }

  function choose(entry, reveal = false) {
    if (entry.kind !== "answer") {
      if (entry.kind !== "file") deps.memory?.learn(norm(search.value).trim(), pickKey(entry));
      deps.open(entry, { reveal });
      return;
    }
    const node = body.querySelector(".launcher-answer");
    Promise.resolve(deps.copy(entry.copy)).then(() => {
      if (disposed) return;
      node?.classList.add("copied");
      const kind = node?.querySelector(".launcher-kind");
      if (kind) kind.textContent = t("launcher.copied");
      setTimeout(() => { if (!disposed) deps.close(); }, 600);
    }).catch(() => {});
  }

  function draw() {
    if (disposed) return;
    const query = search.value.trim();
    const worked = answer(query, deps.lang);
    const known = launcherResults(data, search.value);
    const paths = new Set(known.map((entry) => pathKey(entry.path)));
    results = [
      ...(worked ? [{ kind: "answer", name: worked.text, from: worked.from, copy: worked.copy }] : []),
      ...known,
      ...(files.query === query ? files.list.filter((file) => !paths.has(pathKey(file.path))) : []),
    ];
    active = Math.min(active, Math.max(0, results.length - 1));
    body.innerHTML = "";
    if (!results.length) {
      const note = el("div", "stack-empty");
      note.textContent = query ? t(loaded ? "add.none" : "overhaul.loading") : t("launcher.empty");
      body.appendChild(note);
      search.removeAttribute("aria-activedescendant");
    }
    // Without a query the list is grouped like Start: open now, pinned, most used.
    const sections = !query;
    let section = "";
    results.forEach((entry, i) => {
      const kind = entry.kind === "window" ? "launcher.sectionOpen" : entry.kind === "pin" ? "launcher.sectionPinned" : entry.kind === "app" ? "launcher.sectionFrequent" : entry.kind === "file" ? "launcher.sectionFiles" : "";
      if ((sections || entry.kind === "file") && kind && kind !== section) {
        section = kind;
        const head = el("div", "launcher-section"); head.textContent = t(kind); head.setAttribute("role", "presentation");
        body.appendChild(head);
      }
      body.appendChild(row(entry, i));
    });
    markActive();
    deps.relayout();
  }

  function row(entry, i) {
    const node = el("div", "add-row launcher-row");
    node.id = `launcher-row-${i}`;
    node.setAttribute("role", "option");
    node.addEventListener("pointerdown", (e) => e.preventDefault()); // keep focus in the search box
    node.addEventListener("click", (e) => choose(entry, e.ctrlKey));
    node.addEventListener("pointermove", () => { if (active !== i) { active = i; markActive(); } });
    if (entry.kind === "answer") {
      node.classList.add("launcher-answer");
      node.innerHTML = `<span class="launcher-from"></span><strong></strong><span class="launcher-kind"></span>`;
      node.querySelector(".launcher-from").textContent = `${entry.from} =`;
      node.querySelector("strong").textContent = entry.name;
      node.querySelector(".launcher-kind").textContent = t("launcher.copy");
      return node;
    }
    node.innerHTML = `<span class="add-ico"></span><span class="add-name"></span><span class="launcher-kind"></span>`;
    node.querySelector(".add-name").textContent = entry.name;
    if (entry.place) {
      const place = el("small", "launcher-place"); place.textContent = entry.place; place.title = entry.path;
      node.querySelector(".add-name").append(place);
    }
    node.querySelector(".launcher-kind").textContent = t(entry.kind === "action" ? "refine.actions" : entry.kind === "window" || (entry.hwnd && deps.switchesToOpen) ? "launcher.switch" : entry.folder ? "launcher.folder" : "launcher.open");
    const ico = node.querySelector(".add-ico");
    const look = pinFallback({ name: entry.name, path: entry.path, kind: entry.folder ? "folder" : "app" });
    ico.classList.add("launcher-fallback");
    ico.style.setProperty("--fb-deep", look.deep);
    ico.style.setProperty("--fb-ink", look.ink);
    ico.textContent = look.letter;
    if (entry.glyph || look.glyph) ico.innerHTML = icon(entry.glyph || look.glyph);
    if (!entry.folder && entry.kind !== "action") {
      (entry.kind === "file" ? deps.fileIcon : deps.appIcon)(entry.path).then((uri) => {
        if (!uri || disposed || !node.isConnected) return;
        const img = document.createElement("img");
        img.alt = ""; img.draggable = false; img.src = uri;
        img.addEventListener("error", () => img.remove(), { once: true });
        ico.replaceChildren(img);
      }).catch(() => {});
    }
    return node;
  }

  async function load() {
    const [windows, installed, frequent, actions] = await Promise.allSettled([deps.listWindows(), deps.listInstalled(), deps.listFrequent(), deps.listActions()]);
    if (disposed) return;
    const value = (r) => (r.status === "fulfilled" && Array.isArray(r.value) ? r.value : []);
    data = { picks, pinned: deps.pinned(), actions: value(actions), windows: value(windows), installed: value(installed), frequent: value(frequent) };
    loaded = true;
    draw();
  }

  draw();
  load();
  return {
    focus: () => { if (!disposed) search.focus(); },
    dispose: () => { disposed = true; clearTimeout(filesTimer); },
  };
}

function el(tag, className) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  return node;
}
