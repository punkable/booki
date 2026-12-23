/* The dots of the open apps, and the ones asking for attention. Which windows
   are open, and whose each one is, comes from Rust (running.rs). */

import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { openState, trashState } from "../live-state.js";
import { paintAppWidget } from "./app-widgets.js";
import { dockEl, stackEl } from "./dom.js";
import { checkScreenChange } from "./frame.js";
import { paintTrash } from "./render.js";
import { S } from "./state.js";

/** The open windows of a pin, the front one first; a group has its apps'. */
export function windowsFor(pin) {
  const { windows = [], pins = {} } = openState.value || {};
  const own = new Set((pin?.kind === "group" ? pin.children || [] : [pin]).flatMap((item) => pins[item?.id] || []));
  return windows.filter((w) => own.has(w.hwnd));
}

/** What a screen reader hears about a pin's open windows ("" when none). */
const said = (count) => (count > 1 ? t("a11y.runningWindows").replace("{n}", String(count)) : count ? t("a11y.running") : "");

function paintRunning() {
  if (!S.cfg) return;
  dockEl.querySelectorAll(".tile[data-id]").forEach((tile) => {
    const pin = S.cfg.pinned.find((p) => p.id === tile.dataset.id);
    if (!["app", "folder", "group"].includes(pin?.kind)) return;
    const own = windowsFor(pin);
    if (tile.dataset.appWidget) paintAppWidget(tile, pin, own);
    tile.dataset.running = String(own.length > 0);
    if (own.length) {
      tile.dataset.hwnd = String(own[0].hwnd);
      tile.classList.remove("launching");
      // Up to three dots; numbers are for notifications.
      tile.dataset.windows = String(Math.min(3, own.length));
    } else {
      delete tile.dataset.hwnd;
      delete tile.dataset.windows;
    }
    // The dot and the count are visual; say the same thing to a screen reader.
    const words = said(own.length);
    if (words) tile.setAttribute("aria-description", words);
    else tile.removeAttribute("aria-description");
  });
  paintAttention();
  const group = S.stackOpen && S.cfg.pinned.find((p) => p.id === S.stackItemId && p.kind === "group");
  if (group) stackEl.querySelectorAll(".stack-item[data-child-id]").forEach((cell) => {
    const child = (group.children || []).find((c) => c.id === cell.dataset.childId);
    cell.dataset.running = String(windowsFor(child).length > 0);
  });
}

// Windows flashing on the taskbar. Rust keeps the list and drops a window once
// it comes to the front; a tile shows it when any of its windows is in it.
let attentionHwnds = new Set();
export function setAttention(list) {
  attentionHwnds = new Set((Array.isArray(list) ? list : []).map(Number));
  paintAttention();
}
function paintAttention() {
  dockEl.querySelectorAll(".tile[data-id]").forEach((tile) => {
    const item = S.cfg?.pinned.find((p) => p.id === tile.dataset.id);
    const waiting = !!item && item.kind === "app" && attentionHwnds.size > 0 &&
      windowsFor(item).some((w) => attentionHwnds.has(Number(w.hwnd)));
    if (waiting === tile.classList.contains("attention")) return;
    tile.classList.toggle("attention", waiting);
    if (waiting) tile.setAttribute("aria-description", t("dock.attention"));
    else tile.removeAttribute("aria-description");
  });
}
export function clearAttention(el, item) {
  if (!el?.classList.contains("attention")) return;
  const hwnds = windowsFor(item).map((w) => Number(w.hwnd)).filter((h) => attentionHwnds.has(h));
  for (const h of hwnds) attentionHwnds.delete(h);
  el.classList.remove("attention");
  el.removeAttribute("aria-description");
  if (hwnds.length) dockApi.dismissAttention(hwnds).catch(() => {});
}

/** The bar came out or was drawn anew: ask for what is open and how the bin is.
 *  From then on Rust sends what changes. */
export function lookAtWindows() {
  if (S.hiddenState || S.displayOff) return;
  checkScreenChange();
  if (dockEl.querySelector(".tile.trash")) trashState.ask(paintTrash);
  // Only apps have windows, on their own or in a group.
  if (S.cfg.pinned.some((p) => p.kind === "app" || p.kind === "group")) openState.ask(paintRunning);
}
