/* What the bar drawn by Rust asks of this page (src-tauri/src/bar/acts.rs):
   to open the panel, the menu or the question of a tile. */
import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { mergePins } from "../pins.js";
import { WIDGET_VARIANTS } from "../widgets-meta.js";
import { openAddPanel } from "./add-flyout.js";
import { persist } from "./config-sync.js";
import { dockEl } from "./dom.js";
import { endEdgeMove, enterEdgeMove, updateEdgePreview } from "./edge-move.js";
import { enterEdit } from "./edit-reorder.js";
import { closeStack } from "./flyout.js";
import { fitDock, frameSettled, reframe } from "./frame.js";
import { findPinnedById, isVertical, menuPinTitle } from "./helpers.js";
import { launch, launchModifiers } from "./launch.js";
import { openLauncher } from "./launcher-flyout.js";
import { startPolls, stopPolls } from "./live-widgets.js";
import { closeMenu } from "./menu-core.js";
import { openBackgroundMenu, openMenu } from "./menus.js";
import { removeItem, takeShortcutOff } from "./pin-ops.js";
import { closeTrashPop } from "./popovers.js";
import { render } from "./render.js";
import { S } from "./state.js";
import { collectorQueue, onDownloadChange } from "./collector.js";
import { isFirstPage, nativeBar, soon, staysWhile } from "./native-bar.js";
import { openSuggestionMenu } from "./suggestion.js";
import { showErrorToast } from "./undo-toast.js";
import { checkUpdates, updateWaits } from "./updates.js";
import { closeProductivityPanel, openWidget } from "./widget-editors.js";

const tileOf = (id) => dockEl.querySelector(`.tile[data-id="${CSS.escape(id)}"]`);
const at = ({ x, y }, el) => {
  const box = (el || dockEl).getBoundingClientRect();
  return { clientX: x ?? box.left + box.width / 2, clientY: y ?? box.top + box.height / 2, preventDefault() {}, stopPropagation() {} };
};
async function save(pinned) {
  if (pinned) S.cfg.pinned = pinned;
  if (!(await persist())) return;
  await render();
  reframe();
}

let edgeMoving = null;
const acts = {
  open({ id, shift, ctrl }) {
    const parent = S.cfg.pinned.find((pin) => pin.id === id || (pin.children || []).some((child) => child.id === id));
    if (!parent) return;
    const tile = tileOf(parent.id) || dockEl;
    const item = findPinnedById(id) || parent;
    if (item !== parent && item.id !== parent.id && item.kind === "widget") openWidget(item, tile);
    else launch(tile, item, launchModifiers({ shiftKey: shift, ctrlKey: ctrl }));
  },
  menu(what) {
    const item = what.id && S.cfg.pinned.find((pin) => pin.id === what.id);
    if (item) openMenu(at(what, tileOf(item.id)), item);
    else if (!what.guess || !openSuggestionMenu(at(what))) openBackgroundMenu(at(what));
  },
  // A press on the bar while a panel is open; its own tile toggles it.
  close({ id }) {
    closeMenu(); closeTrashPop();
    if (S.stackOpen && S.stackItemId !== id) closeStack();
    if (S.productivityPanel && S.productivityPanel._itemId !== id) closeProductivityPanel();
  },
  add: () => openAddPanel(dockEl),
  launcher: () => openLauncher(),
  edit: () => enterEdit(),
  edge({ x, y }) {
    S.edgeMove = { x: 0, y: 0, active: true, ready: false, lastX: x, lastY: y, target: S.cfg.edge };
    edgeMoving = enterEdgeMove();
  },
  edgeAt({ x, y }) {
    if (!S.edgeMove) return;
    S.edgeMove.lastX = x; S.edgeMove.lastY = y;
    updateEdgePreview(x, y);
  },
  async edgeEnd({ x, y, cancel }) {
    await edgeMoving;
    acts.edgeAt({ x, y });
    if (S.edgeMove) await endEdgeMove(!cancel);
  },
  async remove({ id }) {
    const item = S.cfg.pinned.find((pin) => pin.id === id);
    if (!item) return;
    if (/\.lnk$/i.test(item.path || "")) await takeShortcutOff(item);
    else await removeItem(id);
  },
  async merge({ id, into }) {
    const next = mergePins(S.cfg.pinned, id, into, t("group.new"));
    if (next !== S.cfg.pinned) await save(next);
  },
  async variant({ id, step }) {
    const item = findPinnedById(id);
    if (!item) return;
    const now = WIDGET_VARIANTS.indexOf(item.style?.variant || "glass");
    item.style = { ...item.style, variant: WIDGET_VARIANTS[(now + step + WIDGET_VARIANTS.length) % WIDGET_VARIANTS.length] };
    await save();
  },
  // Now and then, when no page has been there to look.
  updates: () => checkUpdates(),
  failed({ id }) {
    const item = findPinnedById(id);
    if (item) showErrorToast(t("launch.failed").replace("{name}", () => menuPinTitle(item)));
  },
};

export async function takeBarActs() {
  await dockApi.onBarAct((what) => {
    if (!S.cfg) return;
    dockEl[isVertical() ? "scrollTop" : "scrollLeft"] = what.scroll || 0;
    void acts[what.do]?.(what);
  });
  await dockApi.onBarOut((out) => {
    if (S.hiddenState === !out) return;
    S.hiddenState = !out;
    document.body.classList.toggle("tucked", !out);
    if (out) startPolls();
    else { stopPolls(); acts.close({}); }
  });
  // The first page has a few things to look at a while after Booki starts.
  const leaves = Date.now() + (isFirstPage() ? 120000 : 0);
  staysWhile(() => !!collectorQueue.active || updateWaits() || Date.now() < leaves);
  if (isFirstPage()) setTimeout(soon, 121000);
  onDownloadChange(soon);
  if (nativeBar()) { fitDock(); await frameSettled(); }
  await dockApi.pageReady().catch(() => {});
}
