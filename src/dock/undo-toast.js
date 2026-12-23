/* The toast beside the bar: undo a removal, or report a failure. */

import { t } from "../i18n.js";
import { placeDockNotices } from "./notice-layout.js";
import { findPin } from "../pins.js";
import { S } from "./state.js";
import { baseName } from "./helpers.js";
import { undoToast, esc } from "./dom.js";
import { reframe } from "./frame.js";
import { render } from "./render.js";

// Calls into modules that import this one. dock.js wires them before boot, so
// the imports never form a cycle.
const deps = {};
export function wireUndoToast(fns) { Object.assign(deps, fns); }

let undoRemoval = null;
let undoRemovalTimer = null;
let toastGeneration = 0;

export function hideUndoToast() {
  toastGeneration++;
  clearTimeout(undoRemovalTimer);
  undoRemovalTimer = null;
  undoRemoval = null;
  undoToast?.classList.add("hidden");
  placeDockNotices();
  if (undoToast) undoToast.innerHTML = "";
}

export const placeUndoToast = placeDockNotices;

/** `place` is where it was: its position, its neighbour and its group. */
export function showUndoToast(item, place) {
  if (!undoToast) return;
  clearTimeout(undoRemovalTimer);
  // Remember the neighbour too: a reorder in between must not shift the spot.
  undoRemoval = { item: structuredClone(item), ...place };
  undoToast.innerHTML = `<span>${esc(item.name || baseName(item.path || "Booki"))}</span><button type="button">${esc(t("act.undo"))}</button>`;
  undoToast.classList.remove("hidden");
  placeUndoToast();
  undoToast.querySelector("button")?.addEventListener("click", undoLastRemoval, { once: true });
  undoRemovalTimer = setTimeout(hideUndoToast, 5000);
}

/** A short failure notice in the same toast the save error uses. */
export function showErrorToast(message) {
  if (!undoToast) return;
  hideUndoToast();
  undoToast.innerHTML = `<span>${esc(message)}</span>`;
  undoToast.classList.remove("hidden");
  placeUndoToast();
  undoRemovalTimer = setTimeout(hideUndoToast, 5000);
}

async function undoLastRemoval() {
  if (!undoRemoval || !S.cfg) return;
  const { item, index, afterId, groupId } = undoRemoval;
  hideUndoToast();
  if (findPin(S.cfg.pinned, item.id)) return;
  // Back into its group; onto the bar if the group is gone too.
  const group = groupId && S.cfg.pinned.find((entry) => entry.id === groupId && entry.kind === "group");
  const row = [...(group ? group.children || [] : S.cfg.pinned)];
  const after = afterId ? row.findIndex((entry) => entry.id === afterId) : -1;
  row.splice(afterId === null ? 0 : after >= 0 ? after + 1 : Math.min(index, row.length), 0, item);
  if (group) group.children = row; else S.cfg.pinned = row;
  if (!(await deps.persist())) return;
  await render();
  reframe();
  if (group) deps.refreshOpenStack(group);
}

/** A short notice beside the bar (download finished, battery low). */
export function showNoticeToast(title, detail = "", actions = []) {
  if (!undoToast) return;
  hideUndoToast();
  const generation = toastGeneration;
  undoToast.innerHTML = `<span class="notice-copy"><strong>${esc(title)}</strong>${detail ? `<small>${esc(detail)}</small>` : ""}</span>`;
  undoToast.classList.remove("hidden");
  for (const action of actions) {
    const button = document.createElement("button"); button.type = "button"; button.textContent = action.label;
    button.addEventListener("click", async () => {
      button.disabled = true;
      try { await action.run(); if (generation === toastGeneration) hideUndoToast(); }
      catch (_) { if (generation === toastGeneration) showErrorToast(t("overhaul.failed")); }
    });
    undoToast.append(button);
  }
  placeUndoToast();
  undoRemovalTimer = setTimeout(hideUndoToast, actions.length ? 10000 : 4000);
}
