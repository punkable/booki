/* What the bar drawn by Rust asks of this page (src-tauri/src/bar/acts.rs):
   to open the panel, the menu or the question of a tile. */
import { dock as dockApi } from "../api.js";
import { openAddPanel } from "./add-flyout.js";
import { toggleClipboardStack } from "./clipboard-stack.js";
import { dockEl } from "./dom.js";
import { endEdgeMove, enterEdgeMove, updateEdgePreview } from "./edge-move.js";
import { enterEdit } from "./edit-reorder.js";
import { closeStack } from "./flyout.js";
import { fitDock, frameSettled } from "./frame.js";
import { findPinnedById, isVertical } from "./helpers.js";
import { launch, launchModifiers } from "./launch.js";
import { startPolls, stopPolls } from "./live-widgets.js";
import { closeMenu } from "./menu-core.js";
import { closeTrashPop } from "./popovers.js";
import { S } from "./state.js";
import { videoUrl } from "./system-panel.js";
import { collectorQueue, onDownloadChange } from "./collector.js";
import { isFirstPage, nativeBar, soon, staysWhile } from "./native-bar.js";
import { checkUpdates, updateWaits } from "./updates.js";
import { closeProductivityPanel, openSystemPanel, openWidget, openWidgetHub } from "./widget-editors.js";

const tileOf = (id) => dockEl.querySelector(`.tile[data-id="${CSS.escape(id)}"]`);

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
  details({ id }) {
    const item = findPinnedById(id);
    if (item) openSystemPanel(item, tileOf(id) || dockEl);
  },
  // Rust shows what was copied; a text is edited here.
  clip: ({ id, clip }) => toggleClipboardStack(tileOf(id) || dockEl, id, clip),
  audio: () => openSystemPanel({ id: "__audio", widget: "volume" }, dockEl),
  hub: () => openWidgetHub(),
  // A press on the bar while a panel is open; its own tile toggles it.
  close({ id }) {
    closeMenu(); closeTrashPop();
    if (S.stackOpen && S.stackItemId !== id) closeStack();
    if (S.productivityPanel && S.productivityPanel._itemId !== id) closeProductivityPanel();
  },
  add: () => openAddPanel(dockEl),
  // A link let go on the bar; on the downloads' own card it begins at once.
  link({ url, id }) {
    const wanted = videoUrl(String(url || ""));
    if (!wanted) return;
    const card = id ? tileOf(id) : dockEl.querySelector('.tile.widget[data-widget="collector"]');
    const pinned = card ? findPinnedById(card.dataset.id) : null;
    openSystemPanel({ ...(pinned || { id: "collector", kind: "widget" }), widget: "collector", url: wanted, autoStart: !!id }, card || dockEl);
  },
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
  // Now and then, when no page has been there to look.
  updates: () => checkUpdates(),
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
