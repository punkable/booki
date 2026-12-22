/* Notifications of the apps chosen in Settings, on the notch or beside the bar.
   Unlike Booki's own notices they never wait for a focus block or Do not
   disturb to end: Windows already keeps them in its notification centre. */
import { dock as dockApi, onAppNotice } from "../api.js";
import { t } from "../i18n.js";
import { checkDnd } from "./focus-dnd.js";
import { notify, quiet } from "./notices.js";

export async function showAppNotice({ id, appId, app, title, body, more = 0 }) {
  await checkDnd();
  if (quiet()) return;
  const extra = more > 0 ? t("appNotice.more").replace("{n}", () => String(more)) : "";
  const detail = [body, extra].filter(Boolean).join(" · ") || (title ? "" : t("appNotice.new"));
  await notify(title ? `${app}: ${title}` : app, detail, {
    actions: [{ label: t("appNotice.open"), run: async () => {
      await dockApi.launch(`shell:AppsFolder\\${appId}`, []);
      await dockApi.appNoticeDone(id).catch(() => {});
    } }],
  });
}

onAppNotice((notice) => { void showAppNotice(notice).catch(() => {}); });
