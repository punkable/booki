/* The #stack flyout beside the bar: folder and group contents, the add panel and
   the quick launcher. */

import { icon } from "../icons.js";
import { emo } from "../emoji.js";
import { libGlyphSVG } from "../icon-library.js";
import { t } from "../i18n.js";
import { clearStackTint, closeStack, emptyFlyout, onFlyoutClose, showFlyout } from "./flyout.js";
import { enhanceGroupView } from "./group-view.js";
import { groupAppearance } from "../group-style.js";
import { actionGlyph } from "../partners.js";
import { mountFolder } from "./folder-view.js";
import { headButton } from "./flyout-tools.js";
import { S } from "./state.js";
import { paintUnread } from "./unread.js";
import { launchChild, openAll, opensTogether } from "./open-path.js";
import { widgetLabel, syncIcon, resolveIcon, menuPinTitle } from "./helpers.js";
import { dockEl, esc, stackEl } from "./dom.js";
import { cacheWidgetEls } from "./cards/registry.js";
import { syncPolls } from "./live-widgets.js";
import { widgetTile } from "./render.js";

// Widgets whose read-out needs the whole row of a widget hub.
const WIDE_HUB_WIDGETS = new Set(["system", "media", "clipboard", "notes"]);
// A single ring reads fine in one column; two would leave it floating in space.
const SMALL_HUB_WIDGETS = new Set(["battery", "volume", "updates", "collector", "devices", "ai"]);
/** small (1 column), medium (2) or wide (the row): chosen, else by widget type. */
export function hubSize(child) {
  const chosen = child.style?.hubSize;
  if (["small", "medium", "wide"].includes(chosen)) return chosen;
  return WIDE_HUB_WIDGETS.has(child.widget) ? "wide" : SMALL_HUB_WIDGETS.has(child.widget) ? "small" : "medium";
}
/** Re-open the group that is showing so a change to its contents appears. */
/** Draw an open group again after a change to it, where it is and as scrolled
 *  as it was: it never closes, so nothing blinks. */
export async function refreshOpenStack(group) {
  const tile = group && dockEl.querySelector(`.tile[data-id="${group.id}"]`);
  if (!tile || !S.stackOpen || S.stackItemId !== group.id) return;
  const scroll = stackEl.querySelector(".stack-grid")?.scrollTop || 0;
  const focused = stackEl.contains(document.activeElement);
  emptyFlyout();
  await openStack(tile, S.cfg.pinned.find((pin) => pin.id === group.id) || group, { stay: true });
  const grid = stackEl.querySelector(".stack-grid");
  if (!grid) return;
  grid.scrollTop = scroll;
  if (focused) grid.focus({ preventScroll: true });
}
import { closeProductivityPanel, openWidget } from "./widget-editors.js";
import { renameGroup } from "./pin-ops.js";

// Calls into modules that import this one. dock.js wires them before boot, so
// the imports never form a cycle.
const deps = {};
export function wireStack(fns) { Object.assign(deps, fns); }
/** Open a stack; switching to another group/folder replaces the current one. */
export async function toggleStack(tileEl, item) {
  if (S.stackOpen && S.stackItemId === item.id) {
    closeStack();
    return;
  }
  if (S.stackOpen) closeStack();
  await openStack(tileEl, item);
}

/** The group as its tile on the bar: its glyph on its colour, or its first
 *  four apps. */
function groupFace(item) {
  const face = document.createElement("button");
  face.type = "button"; face.className = "stack-head-icon";
  face.title = t("refine.customizeGroup"); face.setAttribute("aria-label", face.title); face.setAttribute("aria-haspopup", "dialog");
  face.addEventListener("click", (event) => deps.openGroupLook(event, item));
  const look = groupAppearance(item);
  if (look.glyph) { face.innerHTML = libGlyphSVG(look.glyph); return face; }
  const minis = (item.children || []).filter((child) => child.kind !== "widget").slice(0, 4);
  if (!minis.length) { face.innerHTML = icon("grid"); return face; }
  face.classList.add("is-grid");
  for (const child of minis) {
    const mini = document.createElement("span"); face.append(mini);
    const put = (src) => { if (src) mini.innerHTML = `<img src="${esc(src)}" alt="" />`; };
    const known = syncIcon(child);
    if (known) put(known); else resolveIcon(child).then(put).catch(() => {});
  }
  return face;
}

function renameField(item) {
  const before = item.name || t("group.new");
  const input = document.createElement("input");
  input.className = "stack-rename"; input.value = item.name || ""; input.placeholder = t("group.new"); input.setAttribute("aria-label", t("refine.name"));
  input.addEventListener("input", () => renameGroup(item, input.value));
  input.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" && e.key !== "Escape") return;
    e.preventDefault();
    if (e.key === "Escape") { e.stopPropagation(); input.value = before; }
    renameGroup(item, input.value, { commit: true });
    input.blur();
  });
  input.addEventListener("blur", () => renameGroup(item, input.value, { commit: true }));
  return input;
}

/** A widget inside a group: its live read-out, two columns wide or the row. */
function widgetCell(item, it, tileEl) {
  const cell = document.createElement("div");
  const tile = widgetTile(it, { inFlyout: true });
  const size = hubSize({ ...it, widget: tile.dataset.widget });
  cell.className = "stack-item stack-widget " + { wide: "stack-widget-wide", small: "stack-widget-small", medium: "stack-widget-half" }[size];
  cell.dataset.childId = it.id;
  const name = document.createElement("span");
  name.className = "stack-widget-name";
  name.textContent = it.name || widgetLabel(tile.dataset.widget);
  cell.append(tile, name);
  cell.addEventListener("click", (event) => {
    if (cell._suppressClick || event.target.closest(".w-controls")) return;
    event.stopPropagation();
    openWidget(it, tileEl);
  });
  deps.wireStackDragOut(cell, item, it);
  cell.addEventListener("contextmenu", (e) => deps.openMenu(e, it, item), { capture: true });
  return cell;
}

function appCell(item, it) {
  const cell = document.createElement("button");
  cell.className = "stack-item";
  if (it.id) cell.dataset.childId = it.id;
  if (it.kind === "action") cell.dataset.action = it.action || "settings";
  // Booki's own Settings pin reads and looks like Settings, not like a folder
  // called "Booki".
  const title = it.kind === "action" ? menuPinTitle(it) : it.name || "";
  const known = syncIcon(it);
  cell.innerHTML = `${known ? `<img src="${esc(known)}" alt="" />` : `<span class="stack-glyph skel"></span>`}<span class="stack-name">${esc(title)}</span>`;
  const art = cell.querySelector(".stack-glyph");
  if (it.kind === "action" && !it.icon) (art || cell.querySelector("img")).outerHTML = `<span class="stack-glyph action-glyph">${icon(actionGlyph(it))}</span>`;
  else if (!known) {
    const letter = () => { art.classList.remove("skel"); art.innerHTML = it.kind === "folder" ? emo("folder", 26) : esc((title[0] || "?").toUpperCase()); };
    resolveIcon(it).then((src) => { if (src) art.outerHTML = `<img src="${esc(src)}" alt="" />`; else letter(); }).catch(letter);
  }
  // The name is right there: say it again only when it does not fit.
  cell.addEventListener("pointerenter", () => { const name = cell.querySelector(".stack-name"); cell.title = name && name.offsetHeight && name.scrollHeight <= name.clientHeight + 1 && name.scrollWidth <= name.clientWidth + 1 ? "" : title; });
  cell.addEventListener("contextmenu", (e) => deps.openMenu(e, it, item));
  cell.addEventListener("click", (e) => {
    if (cell._suppressClick) return; // a drag just happened → don't also launch
    launchChild(it, { newInstance: e.shiftKey });
    closeStack();
  });
  // Drag out or use the context menu to return a member to the dock.
  deps.wireStackDragOut(cell, item, it);
  // The wrapper keeps grid sizing independent of each item's contents.
  const holder = document.createElement("div");
  holder.className = "stack-cell";
  holder.append(cell);
  return holder;
}

function mountGroup(item, { tileEl, tools, grid, signal }) {
  const children = item.children || [];
  if (opensTogether(item).length > 1) {
    const all = headButton("play", t("group.openAll"), () => { void openAll(S.cfg.pinned.find((pin) => pin.id === item.id) || item); closeStack(); });
    all.classList.add("stack-open-all"); tools.append(all);
  }
  const add = headButton("plus", t("apps.addToFolder"), () => deps.addToFolderFromDock(item, "app"));
  add.classList.add("stack-head-add"); tools.append(add);
  // A group with widgets works as a widget board; items keep the order you
  // gave them, so a widget can sit between apps.
  grid.classList.toggle("widget-hub-grid", children.some((it) => it.kind === "widget"));
  if (!children.length) grid.innerHTML = `<div class="stack-empty">${t("stack.emptyGroup")}</div>`;
  children.forEach((it, index) => {
    const cell = it.kind === "widget" ? widgetCell(item, it, tileEl) : appCell(item, it);
    (cell.matches(".stack-item") ? cell : cell.firstElementChild).style.setProperty("--i", Math.min(index, 10));
    grid.append(cell);
  });
  grid.tabIndex = 0;
  grid.setAttribute("aria-label", item.name || t("group.new"));
  grid.addEventListener("keydown", (e) => {
    if (e.key !== "ContextMenu" && !(e.shiftKey && e.key === "F10")) return;
    const cell = e.target.closest("[data-child-id]");
    const child = children.find((it) => it.id === cell?.dataset.childId);
    if (!child) return;
    e.preventDefault(); e.stopPropagation();
    const r = cell.getBoundingClientRect();
    deps.openMenu(new MouseEvent("contextmenu", { clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }), child, item);
  });
  stackEl.addEventListener("contextmenu", (e) => { if (!e.target.closest("button, input, .stack-item")) deps.openMenu?.(e, item); }, { signal });
  return enhanceGroupView(stackEl, tools, grid, item);
}

export async function openStack(tileEl, item, { stay = false } = {}) {
  if (item.kind === "group") item = S.cfg.pinned.find((pin) => pin.id === item.id) || item;
  if (S.stackOpen && S.stackItemId === item.id) return;
  if (S.stackOpen) closeStack();
  if (S.productivityPanel) closeProductivityPanel();
  const isGroup = item.kind === "group";
  S.stackItemId = item.id;
  stackEl.innerHTML = "";
  stackEl.setAttribute("aria-label", item.name || t("group.new"));
  stackEl.classList.toggle("group-stack", isGroup);
  stackEl.classList.toggle("folder-stack", !isGroup);
  stackEl.dataset.id = isGroup ? item.id : "";
  const color = isGroup ? groupAppearance(item).color : "";
  if (color) { stackEl.style.setProperty("--group-color", color); stackEl.classList.add("tinted"); } else clearStackTint();

  // The header says what this is, with its own face; its tools are quiet.
  const head = document.createElement("div"); head.className = "stack-head";
  let face, title;
  if (isGroup) { face = groupFace(item); title = renameField(item); }
  else {
    face = document.createElement("span"); face.className = "stack-head-icon is-folder"; face.innerHTML = emo("folder", 30);
    title = document.createElement("span"); title.className = "stack-title"; title.textContent = item.name;
  }
  const count = document.createElement("span"); count.className = "stack-count";
  if (isGroup) count.textContent = t("library.groupItems").replace("{n}", () => String((item.children || []).length));
  const copy = document.createElement("div"); copy.className = "stack-head-copy"; copy.append(title, count);
  const tools = document.createElement("div"); tools.className = "stack-tools";
  const close = headButton("x", t("stack.close"), closeStack);
  head.append(face, copy, tools, close);
  const grid = document.createElement("div"); grid.className = "stack-grid";
  stackEl.append(head, grid);

  const listeners = new AbortController();
  const dispose = isGroup ? mountGroup(item, { tileEl, tools, grid, signal: listeners.signal })
    : mountFolder(stackEl, item, { head, tools, title, count, grid, openFileMenu: deps.openFileMenu });
  onFlyoutClose(() => { listeners.abort(); dispose(); });

  S.stackOpen = true;
  paintUnread();
  // Pick up any widgets rendered inside the flyout so they poll live while open.
  cacheWidgetEls();
  syncPolls();
  showFlyout(tileEl, { stay });
}
