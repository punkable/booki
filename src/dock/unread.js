/* How many notifications wait for each pinned app, on its icon. Rust counts
   them (app_notices.rs) while Settings has it on; a group shows its apps'. */
import { dock as dockApi, invoke } from "../api.js";
import { t } from "../i18n.js";
import { S } from "./state.js";
import { dockEl, stackEl } from "./dom.js";

let unread = {};
const countOf = (item) => (item?.kind === "group" ? (item.children || []).reduce((sum, child) => sum + countOf(child), 0) : Number(unread[item?.id]) || 0);

function paint(el, item) {
  const count = countOf(item);
  let badge = el.querySelector(":scope > .unread");
  if (!count) { badge?.remove(); return; }
  if (!badge) {
    badge = document.createElement("span");
    badge.className = "unread";
    el.append(badge);
  }
  const text = count > 99 ? "99+" : String(count);
  if (badge.textContent !== text) {
    badge.textContent = text;
    badge.setAttribute("aria-label", t("a11y.unread").replace("{n}", () => String(count)));
    // One more: it answers with a small hop.
    badge.classList.remove("grew"); void badge.offsetWidth; badge.classList.add("grew");
  }
}

export function paintUnread() {
  const pins = S.cfg?.pinned || [];
  for (const tile of dockEl.querySelectorAll(".tile[data-id]")) paint(tile, pins.find((pin) => pin.id === tile.dataset.id));
  if (!S.stackOpen) return;
  const group = pins.find((pin) => pin.id === S.stackItemId);
  for (const cell of stackEl.querySelectorAll(".stack-item[data-child-id]")) paint(cell, group?.children?.find((pin) => pin.id === cell.dataset.childId));
}

const take = (counts) => { unread = counts && typeof counts === "object" ? counts : {}; paintUnread(); };
dockApi.onSystemChange("unread", (event) => take(event?.payload)).catch(() => {});
invoke("app_unread").then(take).catch(() => {});
