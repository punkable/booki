/* The notice beside the bar: undo what was just done, or hear that something
   failed or happened. One at a time; it waits while the pointer is on it. */

import { t } from "../i18n.js";
import { findPin, pinsKey } from "../pins.js";
import { fillNotice } from "./notice-bar.js";
import { placeDockNotices } from "./notice-layout.js";
import { S } from "./state.js";
import { menuPinTitle, syncIcon } from "./helpers.js";
import { undoToast } from "./dom.js";
import { reframe } from "./frame.js";
import { render } from "./render.js";

// Calls into modules that import this one. dock.js wires them before boot, so
// the imports never form a cycle.
const deps = {};
export function wireUndoToast(fns) { Object.assign(deps, fns); }

let timer = 0, left = 0, since = 0, generation = 0;
let undo = null;

function wait(ms) {
  clearTimeout(timer);
  left = ms; since = Date.now();
  timer = setTimeout(hideUndoToast, ms);
}
// Reading it, or reaching for its button, never makes it go.
undoToast?.addEventListener("pointerenter", () => { clearTimeout(timer); left -= Date.now() - since; });
undoToast?.addEventListener("pointerleave", () => { if (!undoToast.classList.contains("hidden") && Number.isFinite(left)) wait(Math.max(left, 1500)); });

export function hideUndoToast() {
  generation++;
  clearTimeout(timer);
  undo = null;
  undoToast?.classList.add("hidden");
  placeDockNotices();
  undoToast?.replaceChildren();
}

export const placeUndoToast = placeDockNotices;

/** Show one line for `ms`. Returns its buttons. */
export function showNotice(content, ms) {
  if (!undoToast) return [];
  hideUndoToast();
  const buttons = fillNotice(undoToast, content);
  undoToast.classList.remove("hidden");
  placeUndoToast();
  if (ms) wait(ms); else left = Infinity;
  return buttons;
}

/** Say that `pin` left the dock and offer it back. `place` is where it was: its
 *  position, its neighbour and its group. */
export function showUndoToast(pin, place, extra = []) {
  const item = structuredClone(pin);
  const count = item.kind === "group" ? (item.children || []).length : 0;
  offerUndo({
    image: syncIcon(item) || "", glyph: "trash",
    text: t("notice.removed").replace("{name}", () => menuPinTitle(item)),
    detail: count ? t("library.groupItems").replace("{n}", () => String(count)) : "",
    actions: extra,
  }, () => putBack(item, place));
}

/** Offer to undo a change to the pins made just now: `before` is how they were.
 *  Only while nothing else has changed them since. */
export function offerPinsBack(content, before) {
  const after = pinsKey(S.cfg.pinned);
  offerUndo(content, () => { if (pinsKey(S.cfg.pinned) === after) S.cfg.pinned = before; });
}

function offerUndo(content, restore) {
  showNotice({ ...content, actions: [{ label: t("act.undo"), glyph: "undo", run: undoLast }, ...(content.actions || [])] }, 7000);
  undo = restore;
}

/** Undo what the notice on the screen offers to. */
export async function undoLast() {
  if (!undo || !S.cfg) return false;
  const restore = undo;
  hideUndoToast();
  const open = S.stackOpen && S.stackItemId;
  restore();
  if (!(await deps.persist())) return false;
  await render();
  reframe();
  if (open) await deps.refreshOpenStack(S.cfg.pinned.find((pin) => pin.id === open));
  return true;
}
// Ctrl+Z does it too, while it is offered.
window.addEventListener("keydown", (event) => {
  if (!undo || event.key.toLowerCase() !== "z" || !(event.ctrlKey || event.metaKey) || event.shiftKey || event.target.closest?.("input, textarea, [contenteditable=true]")) return;
  event.preventDefault();
  void undoLast();
});

function putBack(item, { index, afterId, groupId }) {
  if (findPin(S.cfg.pinned, item.id)) return;
  // Back into its group; onto the bar if the group is gone too.
  const group = groupId && S.cfg.pinned.find((entry) => entry.id === groupId && entry.kind === "group");
  const row = [...(group ? group.children || [] : S.cfg.pinned)];
  const after = afterId ? row.findIndex((entry) => entry.id === afterId) : -1;
  row.splice(afterId === null ? 0 : after >= 0 ? after + 1 : Math.min(index, row.length), 0, item);
  if (group) group.children = row; else S.cfg.pinned = row;
}

/** Something failed: what, and a way on if there is one. */
export function showErrorToast(message, actions = []) {
  return showNotice({ glyph: "alert", tone: "error", text: message, actions }, 7000);
}

/** Something happened (a download finished, a battery is low). */
export function showNoticeToast(title, detail = "", actions = [], glyph = "bell") {
  let mine = 0;
  showNotice({
    glyph, text: title, detail,
    actions: actions.map((action) => ({ label: action.label, run: async (button) => {
      button.disabled = true;
      try { await action.run(); if (mine === generation) hideUndoToast(); }
      catch (_) { if (mine === generation) showErrorToast(t("overhaul.failed")); }
    } })),
  }, actions.length ? 10000 : 4500);
  mine = generation;
}
