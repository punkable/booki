/* The bar's tooltips. */
import { t } from "../i18n.js";
import { captureHeld, dismissAfterCaptureCheck } from "./capture-session.js";
import { ctxMenu, dockEl } from "./dom.js";
import { findPinnedById, menuPinTitle, widgetLabel } from "./helpers.js";
import { windowsFor } from "./running-windows.js";
import { S } from "./state.js";
import { suggested } from "./suggestion.js";
import { createDockTooltip } from "./tooltip.js";

export const dockTooltip = createDockTooltip(dockEl, {
  dismiss: dismissAfterCaptureCheck,
  preserve: captureHeld,
  edge: () => S.cfg.edge,
  blocked: () => S.editMode || !!S.dragging || S.hiddenState || S.stackOpen || !!document.querySelector(".productivity-panel, .note-editor") || !ctxMenu.classList.contains("hidden"),
  describe: (el) => {
    const guess = suggested(el);
    if (guess) return guess;
    const pin = findPinnedById(el.dataset.id);
    if (!pin) return null;
    // A Windows tooltip: the name, and a second line only when it adds
    // something the tile can't show (text it cuts off, several windows).
    let name = pin.kind === "group" ? menuPinTitle(pin) : pin.name || el.getAttribute("aria-label");
    let detail = "";
    if (pin.kind === "widget") { name = pin.style?.device || widgetLabel(pin.widget); detail = clippedText(el, name); }
    else if (pin.kind === "action" || pin.kind === "trash") name = el.getAttribute("aria-label") || name;
    else if (el.dataset.running === "true" && S.cfg.focusIfRunning !== false) {
      const count = windowsFor(pin).length;
      if (count > 1) detail = t("hint.pickWindow").replace("{n}", String(count));
    }
    return { name, detail };
  },
});
export function hideTip() { dockTooltip.hide(); }
/** The full text of a widget's lines that the tile cuts off (an ellipsis
   like "Portapa…", or a scrolling line), so the tooltip can show it. */
function clippedText(el, name) {
  const cut = [...el.querySelectorAll(".w-pv-title, .w-pv-sub")]
    .filter((line) => line.scrollWidth > line.clientWidth + 1)
    // A scrolling line repeats its text for the loop; read one copy.
    .map((line) => (line.querySelector(".mq > span") || line).textContent.trim())
    .filter((text) => text && text !== name);
  const text = [...new Set(cut)].join(" · ");
  return text.length > 140 ? `${text.slice(0, 139)}…` : text;
}
