/* Switching to a saved profile from the dock. */
import { dock as dockApi, logMessage } from "../api.js";
import { ensureLang, t } from "../i18n.js";
import { S } from "./state.js";
import { applyAll, maybeSyncCtxMenu } from "./config-sync.js";
import { render } from "./render.js";
import { reframe } from "./frame.js";
import { showErrorToast } from "./undo-toast.js";

export async function applyProfile(name) {
  let fresh;
  try { fresh = await dockApi.profileApply(name); } catch (error) {
    logMessage("error", `profile: ${error}`);
    showErrorToast(t("overhaul.failed"));
    return;
  }
  S.cfg = fresh;
  await ensureLang(S.cfg.language);
  maybeSyncCtxMenu(); applyAll();
  await render();
  reframe();
}
