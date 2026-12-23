/* A new Booki can pin newer versions of the plugins it installed. A while after
   it starts, say so once per set of versions. Nothing downloads here: updating
   stays a deliberate click on the Plugins page, and a widget keeps its settings
   because it refers to the plugin by id, not by its files. */
import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { notify } from "./notices.js";

const AFTER_START = 90 * 1000;
const TOLD = "booki.pluginUpdatesTold";

export function startPluginUpdateChecks() {
  setTimeout(async () => {
    const outdated = await dockApi.pluginsOutdated().catch(() => []);
    const key = (outdated || []).join("|");
    try { if (!key || localStorage.getItem(TOLD) === key) return; localStorage.setItem(TOLD, key); } catch (_) { return; }
    await notify(t("plugins.updatesTitle"), t("plugins.updatesBody").replace("{list}", () => outdated.join(", ")), { glyph: "plugins",
      actions: [{ label: t("plugins.review"), run: () => dockApi.openSettingsTab("plugins") }] });
  }, AFTER_START);
}
