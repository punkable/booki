/* Opening what a pin points at. A pin whose app was uninstalled or moved must
   say so: before this the icon pulsed for a few seconds and nothing followed. */
import { dock as dockApi, logMessage } from "../api.js";
import { t } from "../i18n.js";
import { isDictate } from "../partners.js";
import { scheduleHide } from "./autohide.js";
import { menuPinTitle } from "./helpers.js";
import { dictate } from "./partner-actions.js";
import { S } from "./state.js";
import { windowsFor } from "./running-windows.js";
import { showErrorToast } from "./undo-toast.js";

export async function openPath(item, verb, tile) {
  try {
    await dockApi.launch(item.path, item.args || [], verb);
    return true;
  } catch (error) {
    logMessage("warn", `launch: ${error}`);
    tile?.classList.remove("launching");
    showErrorToast(t("launch.failed").replace("{name}", () => menuPinTitle(item)));
    return false;
  }
}

/** Open something from inside a group. Same as on the bar: an app that is
 *  already open comes forward, unless a new window is asked for. */
export function launchChild(item, { newInstance = false } = {}) {
  if (isDictate(item)) {
    S.pinnedReveal = false; scheduleHide(); // the text goes to the window behind
    return dictate();
  }
  if (item.kind === "action") return dockApi.openSettings();
  if (!item.path) return undefined;
  const open = item.kind === "app" && !newInstance && S.cfg.focusIfRunning !== false ? windowsFor(item) : [];
  return open.length ? dockApi.focusWindow(Number(open[0].hwnd)) : openPath(item);
}

export const opensTogether = (group) => (group.children || []).filter((item) => ["app", "folder"].includes(item.kind) && item.path);

/** Open everything a group holds, like a set of apps for one job. What is
 *  already open only comes forward, and first, so the new windows end on top. */
export async function openAll(group) {
  const items = opensTogether(group);
  const isOpen = (item) => item.kind === "app" && windowsFor(item).length > 0;
  for (const item of [...items.filter(isOpen), ...items.filter((item) => !isOpen(item))]) {
    await launchChild(item);
    // One after another: a dozen programs starting at once stall a slow disk.
    await new Promise((resolve) => setTimeout(resolve, 180));
  }
}
