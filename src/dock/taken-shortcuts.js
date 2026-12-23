/* A shortcut another program already has does nothing, and nothing says so:
   the dock does, once for each combination. */
import { dock as dockApi } from "../api.js";
import { curLang, t } from "../i18n.js";
import { formatHotkey } from "../settings/hotkey-labels.js";
import { hideUndoToast, showNoticeToast } from "./undo-toast.js";

const KEY = "booki.shortcutsTold";

export async function sayTakenShortcuts() {
  const refused = await dockApi.hotkeysRefused().catch(() => []);
  let told = [];
  try { told = JSON.parse(localStorage.getItem(KEY)) || []; } catch (_) { /* never told */ }
  // One that works again may be told anew if it is lost later.
  localStorage.setItem(KEY, JSON.stringify(refused));
  const fresh = refused.filter((keys) => !told.includes(keys));
  if (!fresh.length) return;
  showNoticeToast(t("sc.busy").replace("{keys}", () => fresh.map((keys) => formatHotkey(keys, curLang())).join(", ")), "",
    [{ label: t("sc.change"), run: () => { hideUndoToast(); return dockApi.openSettingsTab("system"); } }], "keyboard");
}
