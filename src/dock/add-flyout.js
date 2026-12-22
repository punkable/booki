/* "Add to the dock": apps, widgets and files, in the dock's flyout. */
import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { buildAddPanel } from "./add-panel.js";
import { S } from "./state.js";
import { widgetLabel } from "./helpers.js";
import { dockEl, stackEl } from "./dom.js";
import { widgetPresent } from "./cards/registry.js";
import { clearStackTint, closeStack, onFlyoutClose, showFlyout } from "./flyout.js";
import { addPaths, addWidget, onAddApp, onAddFolder } from "./pin-ops.js";

function flattenPinned(items) {
  return (items || []).flatMap((it) => [it, ...flattenPinned(it.children)]);
}

export function openAddPanel(anchorEl = dockEl, tab = "apps") {
  if (S.stackOpen) closeStack();
  clearStackTint();
  S.stackItemId = "__add";
  stackEl.classList.add("add-mode");
  stackEl.setAttribute("aria-label", t("add.title"));
  let relayout = () => {};
  const panel = buildAddPanel(stackEl, {
    dock: dockEl,
    t,
    tab,
    pinned: () => flattenPinned(S.cfg.pinned),
    listWindows: () => dockApi.listWindows(),
    listInstalled: () => dockApi.listInstalledApps(),
    listFrequent: () => S.cfg.usageRecommendationsEnabled === false ? Promise.resolve([]) : dockApi.frequentApps(50).then((apps) => apps.filter((a) => !(S.cfg.ignoredAppSuggestions || []).includes(a.path.replaceAll("\\", "/").toLowerCase()))),
    identities: (paths) => dockApi.appIdentities(paths),
    appIcon: (path) => dockApi.appIcon(path),
    invalidateIcons: () => dockApi.invalidateIcons(),
    widgetLabel,
    widgetPresent,
    addPath: async (path) => { if (!(await addPaths([path], undefined, null, { showError: false }))) throw new Error("app save failed"); },
    addWidget: async (type) => { if (!(await addWidget(type, { showError: false }))) throw new Error("widget save failed"); },
    browseFile: () => { closeStack(); onAddApp(); },
    browseFolder: () => { closeStack(); onAddFolder(); },
    close: closeStack,
    relayout: () => relayout(),
  });
  onFlyoutClose(panel.dispose);
  S.stackRefreshPins = panel.refreshPins;
  relayout = showFlyout(anchorEl, { focus: panel.focus });
}
