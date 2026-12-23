/* What closes things: a press outside, Escape, or going to another app. */
import { scheduleHide, wantsHideNow } from "./autohide.js";
import { dockTooltip } from "./bar-tooltip.js";
import { dismissAfterCaptureCheck } from "./capture-session.js";
import { moveMenuFocus } from "./context-menu.js";
import { closestSel, ctxMenu, dockEl } from "./dom.js";
import { cancelDrag, exitEdit } from "./edit-reorder.js";
import { closeStack } from "./flyout.js";
import { reportDockMaterial } from "./hit-regions.js";
import { resetMagnify } from "./magnify.js";
import { closeMenu } from "./menu-core.js";
import { closeTrashPop } from "./popovers.js";
import { S } from "./state.js";
import { closeProductivityPanel, insideWidgetPanel } from "./widget-editors.js";

// Exit edit mode by clicking empty space or pressing Escape.
window.addEventListener("pointerdown", (e) => {
  if (S.editMode && !closestSel(e.target, ".tile, .edit-toolbar")) exitEdit();
  // Clicking anywhere outside the trash confirmation cancels it (never delete
  // on an ambiguous gesture).
  if (S.trashPop && !closestSel(e.target, ".trash-pop")) {
    closeTrashPop();
    S.pinnedReveal = false;
    scheduleHide();
  }
});

ctxMenu.addEventListener("click", (e) => e.stopPropagation());
ctxMenu.addEventListener("keydown", (e) => {
  if (ctxMenu.getAttribute("role") === "dialog") {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); if (!ctxMenu._onEscape?.()) closeMenu(); }
    if (e.key === "Tab") {
      const fields = [...ctxMenu.querySelectorAll('button:not([disabled]), input:not([disabled])')].filter((el) => el.offsetParent !== null && el.tabIndex >= 0);
      const at = fields.indexOf(document.activeElement);
      if (fields.length && ((e.shiftKey && at <= 0) || (!e.shiftKey && at === fields.length - 1))) { e.preventDefault(); fields[e.shiftKey ? fields.length - 1 : 0].focus(); }
      e.stopPropagation();
    }
    return;
  }
  if ((e.key === "Escape" || e.key === "ArrowLeft") && ctxMenu._back) { e.preventDefault(); e.stopPropagation(); ctxMenu._back(); return; }
  if (e.key === "ArrowRight" && document.activeElement?.getAttribute("aria-haspopup") === "menu") { e.preventDefault(); e.stopPropagation(); document.activeElement.click(); return; }
  if (moveMenuFocus(e, ctxMenu)) e.stopPropagation();
  if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); e.stopPropagation(); closeMenu(); }
});
window.addEventListener("click", closeMenu);
function dismissUnfocusedPanels() {
  closeMenu();
  closeStack();
  if (S.productivityPanel) closeProductivityPanel();
  reportDockMaterial();
  // Focus moved to another app → release a pinned reveal so the dock can tuck
  // back into the notch instead of lingering on top of whatever the user opened.
  if (S.pinnedReveal) {
    S.pinnedReveal = false;
    scheduleHide();
  }
}
window.addEventListener("blur", () => dismissAfterCaptureCheck(() => {
  if (!S.cfg?.captureVisible || !document.hasFocus()) dismissUnfocusedPanels();
}));
window.addEventListener("booki:capture-ended", () => {
  if (!document.hasFocus()) dismissUnfocusedPanels();
  if (!dockEl.matches(":hover")) { resetMagnify(); dockTooltip.hide(); }
  if (wantsHideNow()) scheduleHide();
});
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    // Escape while renaming a group: revert handled on the input; don't close
    // the whole flyout if the rename field still has focus.
    if (document.activeElement && document.activeElement.classList.contains("stack-rename")) {
      return;
    }
    closeMenu();
    exitEdit();
    closeStack();
    cancelDrag();
    closeTrashPop();
    // Closing an absent panel would still release a pinned reveal and tuck the dock away.
    if (S.productivityPanel) closeProductivityPanel();
  }
});

// Every flyout dismisses the same way: a press anywhere outside it, Escape, or
// switching to another app closes it. The context menu sits outside #stack;
// its items act on the open flyout, so pressing it never counts as outside.
window.addEventListener("pointerdown", (e) => {
  // Neither does a notice: undoing something in an open group keeps it open.
  if (closestSel(e.target, "#ctx-menu, #undo-toast")) return;
  if (S.stackOpen && !closestSel(e.target, "#stack, .group-view-list") && !closestSel(e.target, ".tile")) closeStack();
  if (S.productivityPanel && !insideWidgetPanel(e.target)) closeProductivityPanel();
  if (S.trashPop && !S.trashPop.contains(e.target)) {
    if (S.trashPop._leave) S.trashPop._leave();
    else { closeTrashPop(); S.pinnedReveal = false; scheduleHide(); }
  }
});
