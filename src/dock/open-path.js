/* Opening what a pin points at. A pin whose app was uninstalled or moved must
   say so: before this the icon pulsed for a few seconds and nothing followed. */
import { dock as dockApi, logMessage } from "../api.js";
import { t } from "../i18n.js";
import { menuPinTitle } from "./helpers.js";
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
