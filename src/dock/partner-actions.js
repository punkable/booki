/* What the dock does with Blip and Hex. */
import { dock as dockApi, invoke, logMessage } from "../api.js";
import { t } from "../i18n.js";
import { partner } from "../partners.js";
import { menuActions } from "./context-menu.js";
import { ctxMenu, dockEl } from "./dom.js";
import { addMenuHead, closeMenu, placeMenu, resetMenu } from "./menu-core.js";
import { hideUndoToast, showErrorToast, showNotice } from "./undo-toast.js";

const openPartner = async (id) => {
  const { path } = await partner(id);
  if (path) await dockApi.launch(path, []);
};

/** Hand files to Blip. When its menu offers a list (people, devices), ask here
 *  which one, beside `at` (a tile, or the bar). */
export async function sendWithBlip(paths, at = dockEl, choice = null) {
  if (!paths?.length) return;
  showNotice({ glyph: "send", text: t("blip.opening") }, 12000);
  let sent = "missing";
  try { sent = await invoke("blip_send", { paths, choice }); } catch (error) { logMessage("warn", `blip: ${error}`); }
  hideUndoToast();
  if (sent === "done") return;
  if (sent?.choose?.length) {
    const r = at.getBoundingClientRect();
    resetMenu();
    addMenuHead(t("blip.choose"));
    const { add } = menuActions(ctxMenu, closeMenu);
    for (const name of sent.choose) add("send", name, () => sendWithBlip(paths, at, name));
    placeMenu({ clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 });
    return;
  }
  showErrorToast(t("blip.missing"), [{ label: t("blip.open"), run: () => { hideUndoToast(); return openPartner("blip").catch(() => {}); } }]);
}

/** Start dictating, or finish and let Hex write it down. */
export async function dictate() {
  try { await invoke("dictate"); } catch (error) {
    logMessage("warn", `hex: ${error}`);
    showErrorToast(t("hex.failed"), [{ label: t("hex.open"), run: () => { hideUndoToast(); return openPartner("hex").catch(() => {}); } }]);
  }
}
