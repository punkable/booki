/* Confirmation popovers beside the bar (trash, move) and how they open and close. */

import { dock as dockApi, logMessage } from "../api.js";
import { t } from "../i18n.js";
import { trashState } from "../live-state.js";
import { reduceMotion } from "./motion.js";
import { placeBesideBar } from "./placement.js";
import { S } from "./state.js";
import { baseName } from "./helpers.js";
import { fillNotice } from "./notice-bar.js";
import { hideUndoToast, showErrorToast, showNotice } from "./undo-toast.js";
import { dockEl } from "./dom.js";
import { reframe, applyFrame } from "./frame.js";
import { scheduleHide } from "./autohide.js";

// ─────────────────────── Trash confirmation ───────────────────────
// A small in-dock popover: nothing is ever deleted without an explicit yes.
// Files go to the Recycle Bin (undoable), never a permanent delete.

let popSeq = 0;

/** A question, or a small editor, beside the bar, in the one line of every
 *  notice. Closes itself before running what was chosen. */
export function askBesideBar(content) {
  closeTrashPop();
  S.pinnedReveal = true; // keep the dock open while the question is on screen
  const pop = document.createElement("div");
  pop.className = "trash-pop";
  const done = () => { closeTrashPop(); S.pinnedReveal = false; scheduleHide(); };
  fillNotice(pop, { ...content, actions: content.actions.map((action) => ({ ...action, run: async () => {
    // The dock stays out until what was chosen has finished.
    closeTrashPop();
    try { await action.run?.(); } finally { if (!S.trashPop) { S.pinnedReveal = false; scheduleHide(); } }
  } })) });
  pop._leave = content.leave ? () => { content.leave(); done(); } : done;
  showConfirmPop(pop, content.hint);
  return pop;
}
const cancel = () => ({ label: t("trash.cancel") });

/* Show a yes/no popover as an alertdialog: named by its question, described
   by its detail line, with the first button focused once it is visible so a
   keyboard user can answer it. closeTrashPop hands focus back. */
function showConfirmPop(pop, hint = "") {
  const id = `trash-pop-${++popSeq}`;
  const [text, detail] = [pop.querySelector(".notice-copy strong"), pop.querySelector(".notice-copy small")];
  pop.setAttribute("role", text ? "alertdialog" : "dialog");
  if (text) { text.id = `${id}-text`; pop.setAttribute("aria-labelledby", text.id); }
  if (detail) { detail.id = `${id}-sub`; pop.setAttribute("aria-describedby", detail.id); }
  else if (hint) pop.setAttribute("aria-description", hint);
  const back = document.activeElement;
  pop._returnFocus = back instanceof HTMLElement && back !== document.body ? back : null;
  placePop(pop);
  S.trashPop = pop;
  // placePop reveals the popover after ~70 ms; focus it once it is shown.
  setTimeout(() => requestAnimationFrame(() => {
    if (S.trashPop === pop) pop.querySelector("input, button")?.focus({ preventScroll: true });
  }), 90);
}
// Dismiss a popover along the same path it entered (fade + slight drop), then
// run `done`. Under reduced motion the removal is immediate.
export function dismissPop(pop, done) {
  const finish = () => {
    pop.remove();
    if (done) done();
  };
  if (!pop || !pop.isConnected) {
    if (pop) pop.remove();
    if (done) done();
    return;
  }
  if (reduceMotion()) return finish();
  pop.classList.add("closing");
  setTimeout(finish, 180);
}
export function closeTrashPop() {
  const pop = S.trashPop;
  S.trashPop = null;
  // Give focus back to where it was, unless the user already moved it.
  const back = pop?._returnFocus;
  if (back?.isConnected && pop.contains(document.activeElement)) back.focus({ preventScroll: true });
  dismissPop(pop, () => {
    // Shrink the window only after the exit finishes, or it would clip it.
    if (!S.trashPop) {
      document.body.classList.remove("pop-open");
      reframe();
    }
  });
}

// Place a dock popover (trash confirm / first-run tips) NEXT TO the bar — never
// on top of it — and grow the window so nothing gets clipped.
export function placePop(pop) {
  pop.classList.add("measuring");
  document.body.appendChild(pop);
  document.body.classList.add("pop-open");
  applyFrame(); // grow the window before anything is visible
  const put = () => {
    // Centre on the BAR, not the window: a slot-aligned dock sits off-centre.
    pop.style.left = pop.style.right = pop.style.top = pop.style.bottom = "";
    pop.style.transform = "";
    const { left, top } = placeBesideBar({
      bar: dockEl.getBoundingClientRect(),
      box: { width: pop.offsetWidth, height: pop.offsetHeight },
      edge: S.cfg.edge,
      viewport: { width: window.innerWidth, height: window.innerHeight },
      gap: 12,
    });
    pop.style.left = `${left}px`;
    pop.style.top = `${top}px`;
  };
  put();
  // Reveal only after the window has grown and the popover sits in place.
  setTimeout(() => {
    requestAnimationFrame(() => {
      put();
      pop.classList.remove("measuring");
    });
  }, 70);
  // The coach swaps its content per step WITHOUT re-calling placePop; since the
  // popover is now hard-positioned (no translate centering), re-run put() on
  // any size change so every step stays centered on the bar and in-viewport.
  if (typeof ResizeObserver !== "undefined") {
    // Disconnect once the popover leaves the document. An observer left
    // watching a detached node keeps it (and its whole subtree) alive, and the
    // dock opens one of these for every trash prompt and coach step.
    const ro = new ResizeObserver(() => {
      if (pop.isConnected) put();
      else ro.disconnect();
    });
    ro.observe(pop);
  }
}

export function confirmTrash(paths, emptyBin = false) {
  const n = paths.length;
  const text = emptyBin ? t("trash.emptyAsk")
    : n === 1 ? t("trash.askOne").replace("{name}", () => baseName(paths[0])) : t("trash.ask").replace("{n}", n);
  askBesideBar({
    glyph: "trash", tone: "danger", text,
    // What is thrown away can come back from the bin; what the bin loses cannot.
    detail: emptyBin ? t("trash.emptySub") : "", hint: emptyBin ? "" : t("trash.sub"),
    actions: [{ label: t(emptyBin ? "trash.empty" : "trash.delete"), kind: "danger", run: async () => {
      try {
        if (emptyBin) await dockApi.emptyTrash();
        else await dockApi.trashPaths(paths);
        const tile = dockEl.querySelector(".tile.trash");
        if (tile) {
          tile.classList.remove("gulp");
          void tile.offsetWidth;
          tile.classList.add("gulp");
        }
      } catch (err) {
        // Deletion was blocked (usually Defender's Controlled Folder Access) —
        // explain honestly instead of failing in silence.
        logMessage("error", `trash: ${err}`);
        showNotice({ glyph: "shield", tone: "error", text: t("trash.blocked"), hint: t("trash.blockedSub"),
          actions: [{ label: t("trash.blockedOpen"), run: () => { hideUndoToast(); dockApi.launch("ms-settings:windowsdefender", []).catch(() => {}); } }] }, 12000);
        return;
      }
      await trashState.refresh().catch(() => {});
    } }, cancel()],
  });
}

// Drop-on-folder: ask, then move the files into that folder (shell move —
// undoable with Ctrl+Z in Explorer).
export function confirmMove(paths, item) {
  const n = paths.length;
  const what = n === 1 ? `«${baseName(paths[0])}»` : t("move.n").replace("{n}", n);
  askBesideBar({
    glyph: "folder", hint: t("move.sub"),
    text: t("move.ask").replace("{what}", () => what).replace("{dest}", () => item.name),
    actions: [{ label: t("move.ok"), kind: "primary", run: async () => {
      try {
        await dockApi.movePaths(paths, item.path);
      } catch (err) {
        logMessage("error", `move: ${err}`);
        showErrorToast(t("move.failed"));
      }
    } }, cancel()],
  });
}
