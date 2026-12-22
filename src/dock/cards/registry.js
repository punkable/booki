/* The live cards on the screen, found once per drawing, and what several of
   them share. */
import { icon } from "../../icons.js";
import { dockKeys } from "../dom.js";
import { fitDock, reframe } from "../frame.js";
import { findWidgetPin } from "../helpers.js";
import { S } from "../state.js";
import { widgetGlyph } from "../widget-view.js";

// Cache of live-widget elements by type, rebuilt on each render so the poll
// loop never re-queries the DOM every tick. Invalidated (rebuilt) below.
let widgetEls = {};
export function cacheWidgetEls() {
  widgetEls = {};
  // Bar widgets always; grouped widgets ONLY while their flyout is actually open.
  // The flyout keeps its DOM after closing (until the next open), so gate on
  // stackOpen — otherwise the poll would keep updating hidden grouped widgets.
  // Group tiles on the bar carry small live copies of their widgets too.
  const sel = S.stackOpen ? ".dock .tile.widget, #stack .tile.widget" : ".dock .tile.widget";
  document.querySelectorAll(sel + (S.productivityPanel?.classList.contains("widget-hub") ? ", .widget-hub:not(.is-closing) .tile.widget" : "")).forEach((el) => {
    const w = el.dataset.widget || "";
    (widgetEls[w] || (widgetEls[w] = [])).push(el);
  });
}

// Run fn over every cached element of a widget type (no per-tick DOM query).
export function eachWidget(type, fn) {
  const list = widgetEls[type];
  if (list) list.forEach(fn);
}

export function setWidgetAvailable(el, available) {
  const item = findWidgetPin(el.dataset.id);
  const hide = !!item?.style?.hideWhenUnavailable && !available;
  if (el.classList.contains("conditionally-hidden") === hide) return;
  el.classList.toggle("conditionally-hidden", hide);
  dockKeys.sync();
  requestAnimationFrame(() => { fitDock(); reframe(); });
}

// DOM-based so it also sees widgets rendered inside an open group flyout (they
// poll only while visible). widgetEls is rebuilt by cacheWidgetEls on every
// render and on flyout open/close.
export function widgetPresent(w) {
  const has = (t) => !!(widgetEls[t] && widgetEls[t].length);
  return Array.isArray(w) ? w.some(has) : has(w);
}
export function anyPinnedWidget(predicate, items = S.cfg?.pinned || []) {
  return items.some((item) =>
    (item.kind === "widget" && predicate(item)) ||
    anyPinnedWidget(predicate, item.children || [])
  );
}
export function setCornerGlyph(el, name, key) {
  // The ring's own glyph becomes the device kind or provider logo.
  const glyph = el.querySelector(".w-ring-ico") || el.querySelector(".w-ico");
  if (!glyph || glyph.dataset.key === key) return;
  glyph.dataset.key = key; glyph.innerHTML = icon(name);
  glyph.classList.remove("w-glyph-swap"); void glyph.offsetWidth; glyph.classList.add("w-glyph-swap");
  el.dataset.glyph = key;
}
export function resetGlyph(el, type) {
  const glyph = el.querySelector(".w-ring-ico");
  if (!glyph?.dataset.key) return;
  delete glyph.dataset.key; delete el.dataset.glyph; glyph.innerHTML = widgetGlyph(type, 14);
}
