/* An open folder: its files as icons, as a list with their date and size, or
   as a gallery when they are pictures. Rust lists, sorts and searches the
   whole folder; this shows a batch at a time, like Explorer. */
import { partnerNow } from "../partners.js";
import { dock as dockApi } from "../api.js";
import { emo } from "../emoji.js";
import { curLang, t } from "../i18n.js";
import { createFolderNavigation } from "./folder-navigation.js";
import { densityWheel, flyoutPicker, flyoutSearch, gridArrows, headButton } from "./flyout-tools.js";
import { closeStack } from "./flyout.js";
import { applyFrame } from "./frame.js";
import { findPinnedById, resolveIcon, syncIcon } from "./helpers.js";
import { esc } from "./dom.js";
import { dateText, sizeText, whenOf } from "./folder-text.js";
import { openPath } from "./open-path.js";
import { persist } from "./config-sync.js";
import { S } from "./state.js";

const PAGE = 36;
const VIEWS = ["list", "icons", "gallery"];
const ORDERS = [["modified", "integral.sortModified"], ["name", "integral.sortName"], ["name-desc", "integral.sortNameDescending"]];
// Files that get a real thumbnail, as in Explorer, instead of their type icon.
const PICTURE = /\.(jpe?g|png|gif|bmp|webp|avif|heic|heif|tiff?|mp4|mkv|mov|avi|webm|m4v|wmv)$/i;

const thumbs = new Map(); // "path|size" → data uri, or null after a miss
function rememberThumb(key, src) {
  if (thumbs.size >= 400) thumbs.delete(thumbs.keys().next().value);
  thumbs.set(key, src);
}

/** A file dragged out into Explorer or another app: a real drag of Windows, so
 *  where it lands decides copy or move. */
function dragsOut(cell, file) {
  cell.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const stop = new AbortController();
    const { signal } = stop;
    window.addEventListener("pointermove", (move) => {
      if (Math.hypot(move.clientX - event.clientX, move.clientY - event.clientY) < 12) return;
      stop.abort();
      cell._suppressClick = true;
      setTimeout(() => (cell._suppressClick = false), 600);
      dockApi.dragOutFiles([file.path], cell.querySelector("img")?.src || null);
    }, { signal });
    for (const end of ["pointerup", "pointercancel"]) window.addEventListener(end, () => stop.abort(), { signal });
  });
}

/** Draw the file: its thumbnail, its icon, or its letter. */
function paintArt(cell, file, gallery) {
  const art = cell.querySelector(".stack-glyph");
  const put = (src, thumb) => { if (art.isConnected || !cell.isConnected) art.outerHTML = `<img${thumb ? ' class="thumb"' : ""} src="${esc(src)}" alt="" />`; };
  const plain = () => {
    const known = syncIcon(file);
    if (known) { put(known); return; }
    const letter = () => { art.classList.remove("skel"); art.innerHTML = file.is_dir ? emo("folder", 40) : esc((file.name[0] || "?").toUpperCase()); };
    resolveIcon(file).then((src) => (src ? put(src) : letter())).catch(letter);
  };
  if (file.is_dir || !PICTURE.test(file.name)) { plain(); return; }
  const size = gallery ? 256 : 96;
  const key = `${file.path}|${size}`;
  if (thumbs.get(key)) { put(thumbs.get(key), true); return; }
  dockApi.fileThumbnail(file.path, size).then((src) => { rememberThumb(key, src || null); if (src) put(src, true); else plain(); }).catch(plain);
}

/** Fill the flyout with a folder. Returns what to undo when it closes. */
export function mountFolder(stack, item, { head, tools, title, count, grid, openFileMenu }) {
  partnerNow("blip"); // asked early: a file's menu cannot wait for it
  const navigation = createFolderNavigation({ path: item.path, name: item.name });
  const saved = item.style || {};
  let order = ORDERS.some(([value]) => value === saved.folderOrder) ? saved.folderOrder
    : /[\\/]downloads[\\/]?$/i.test(item.path) ? "modified" : "name"; // what just arrived is what one goes there for
  let chosen = VIEWS.includes(saved.folderView) ? saved.folderView : null;
  const fitting = () => (order === "modified" ? "list" : "icons");
  let view = chosen || fitting();
  let shown = 0, more = false, request = 0, queryTimer = null, section = "", closed = false;

  const back = headButton("take-out", t("next.backFolder"), () => go(navigation.back(), false));
  back.classList.add("stack-back"); back.hidden = true;
  head.prepend(back);
  const crumbs = document.createElement("nav");
  crumbs.className = "stack-breadcrumbs"; crumbs.setAttribute("aria-label", t("m.folder"));

  const search = flyoutSearch(stack, { label: t("integral.searchFolder"), onInput: () => { request++; clearTimeout(queryTimer); queryTimer = setTimeout(() => load(0), 150); } });
  search.input.classList.add("stack-folder-search");
  const picker = flyoutPicker({ glyph: "sliders", label: t("folder.look"), onPick: (value, at) => (at ? setView(value, true) : setOrder(value)),
    sections: [
      { title: t("folder.order"), value: order, options: ORDERS.map(([value, key]) => ({ value, text: t(key) })) },
      { title: t("folder.view"), value: view, options: VIEWS.map((value) => ({ value, text: t(`folder.${value}`) })) },
    ] });
  tools.prepend(search.button, picker.field, headButton("external", t("stack.openExplorer"), () => { openPath({ path: navigation.current.path }); closeStack(); }));
  stack.insertBefore(search.row, grid); stack.insertBefore(crumbs, search.row);

  const keep = () => {
    const pin = findPinnedById(item.id);
    if (!pin) return;
    pin.style = { ...pin.style, folderOrder: order, ...(chosen ? { folderView: chosen } : {}) };
    void persist({}, { showError: false });
  };
  function setOrder(next) {
    if (next === order) return;
    order = next; keep();
    if (!chosen && view !== "gallery" && view !== fitting()) setView(fitting()); else load(0);
  }
  function setView(next, mine = false) {
    if (mine) { chosen = next; keep(); }
    if (next === view) return;
    view = next; grid.dataset.view = next; picker.set(next, 1); load(0);
  }
  grid.dataset.view = view;

  function cellOf(file, index) {
    const cell = document.createElement("button");
    cell.type = "button"; cell.className = "stack-item"; cell.title = file.name;
    cell.classList.toggle("is-picture", !file.is_dir && PICTURE.test(file.name));
    cell.style.setProperty("--i", Math.min(index, 8));
    const detail = [dateText(file.modified), file.is_dir ? "" : sizeText(file.size)].filter(Boolean).join(" · ");
    cell.innerHTML = `<span class="stack-glyph skel"></span><span class="stack-name">${esc(file.name)}</span>${view === "list" && detail ? `<span class="stack-detail">${esc(detail)}</span>` : ""}`;
    paintArt(cell, file, view === "gallery");
    cell.addEventListener("contextmenu", (event) => openFileMenu(event, file, () => go(file)));
    cell.addEventListener("click", () => {
      if (cell._suppressClick) return; // it was just dragged out
      if (file.is_dir) { go(file); return; }
      openPath(file); closeStack();
    });
    if (!file.is_dir) dragsOut(cell, file);
    return cell;
  }

  const say = (text, role) => { const note = document.createElement("p"); note.className = "stack-empty"; if (role) note.setAttribute("role", role); note.textContent = text; return note; };
  const sentinel = document.createElement("div");
  sentinel.className = "stack-sentinel"; sentinel.setAttribute("aria-hidden", "true");
  const nearEnd = new IntersectionObserver((entries) => {
    if (entries.some((entry) => entry.isIntersecting) && more && grid.getAttribute("aria-busy") !== "true") load(shown);
  }, { root: grid, rootMargin: "160px" });

  async function load(offset) {
    if (closed) return;
    const mine = ++request;
    grid.setAttribute("aria-busy", "true");
    try {
      const rows = (await dockApi.listDir(navigation.current.path, offset, PAGE + 1, search.input.value.trim(), order)) || [];
      if (closed || mine !== request) return;
      grid.querySelector(".stack-load-error")?.remove();
      const batch = rows.slice(0, PAGE);
      more = rows.length > PAGE;
      if (offset === 0) { grid.replaceChildren(); grid.scrollTop = 0; shown = 0; section = ""; }
      sentinel.remove();
      batch.forEach((file, index) => {
        // Headings suit a list; between icons they would leave rows half empty.
        const when = view === "list" && order === "modified" && file.modified ? whenOf(file.modified) : "";
        if (when && when !== section) {
          const heading = document.createElement("div"); heading.className = "stack-section"; heading.textContent = t(`folder.when.${when}`);
          grid.append(heading); section = when;
        }
        grid.append(cellOf(file, index));
      });
      shown += batch.length;
      if (!shown) grid.append(say(t(search.input.value.trim() ? "integral.noFolderMatches" : "stack.empty")));
      // Observed afresh: an end that was in view and still is would never be
      // announced again, and the list stopped there for whoever scrolls fast.
      nearEnd.unobserve(sentinel);
      if (more) { grid.append(sentinel); nearEnd.observe(sentinel); }
      applyFrame();
      if (S.pendingReplace) requestAnimationFrame(S.pendingReplace);
    } catch (_) {
      if (closed || mine !== request) return;
      if (offset === 0) grid.replaceChildren();
      grid.querySelector(".stack-load-error")?.remove();
      const failure = document.createElement("div"); failure.className = "stack-load-error";
      const retry = document.createElement("button"); retry.className = "stack-more"; retry.textContent = t("apps.refresh");
      retry.addEventListener("click", () => load(offset));
      failure.append(say(t("overhaul.failed"), "alert"), retry);
      if (offset === 0) grid.prepend(failure); else grid.append(failure);
      applyFrame();
    } finally {
      if (mine === request && !closed) grid.setAttribute("aria-busy", "false");
    }
  }

  /** What is inside, for the header and to show a folder of photos as one. */
  async function describe(path) {
    count.textContent = "";
    const inside = await dockApi.folderSummary(path).catch(() => null);
    if (closed || !inside || path !== navigation.current.path) return;
    count.textContent = t("library.groupItems").replace("{n}", () => (inside.files + inside.folders).toLocaleString(curLang()));
    if (!chosen) setView(inside.pictures >= 4 && inside.pictures >= inside.files * 0.6 && inside.folders < inside.pictures ? "gallery" : fitting());
  }

  function paintTrail() {
    const trail = navigation.trail;
    crumbs.replaceChildren(...trail.map((entry, index) => {
      const button = document.createElement("button");
      button.type = "button"; button.textContent = entry.name || entry.path; button.title = entry.path;
      if (index === trail.length - 1) button.setAttribute("aria-current", "location");
      else button.addEventListener("click", () => go(navigation.goTo(index), false));
      return button;
    }));
    // At the folder that was opened the trail is just the title again.
    crumbs.hidden = trail.length < 2; back.hidden = !navigation.canGoBack;
    title.textContent = navigation.current.name; title.title = navigation.current.path;
    crumbs.lastElementChild?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  function go(entry, push = true) {
    if (!entry) return;
    clearTimeout(queryTimer); search.input.value = ""; search.row.hidden = true;
    if (push) navigation.enter({ path: entry.path, name: entry.name });
    paintTrail(); void describe(navigation.current.path);
    grid.replaceChildren(say(t("overhaul.loading"), "status"));
    load(0);
  }

  // Open now with placeholders; a big folder must not stall the flyout.
  for (let i = 0; i < 8; i++) {
    const cell = document.createElement("div"); cell.className = "stack-item stack-skel"; cell.style.setProperty("--i", i);
    cell.innerHTML = `<span class="stack-glyph skel"></span><span class="stack-name skel"></span>`;
    grid.append(cell);
  }
  gridArrows(grid, () => view === "list");
  densityWheel(grid, (by) => setView(VIEWS[Math.max(0, Math.min(VIEWS.length - 1, VIEWS.indexOf(view) + by))], true));
  const refresh = (event) => { if (event.key === "F5") { event.preventDefault(); event.stopPropagation(); void describe(navigation.current.path); load(0); } };
  stack.addEventListener("keydown", refresh);
  paintTrail();
  queueMicrotask(() => { void describe(item.path); load(0); });
  return () => { closed = true; request++; clearTimeout(queryTimer); nearEnd.disconnect(); picker.close(); search.dispose(); stack.removeEventListener("keydown", refresh); };
}
