/* Notifications of other apps: the switch, Windows' permission and which apps. */
import React, { useEffect, useRef, useState } from "react";
import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { AppPicker } from "./app-picker.jsx";
import { InfoBar, Row, SettingsSection, Toggle } from "./ui.jsx";

const REFRESH_MS = 4000;
const names = (items = []) => items.flatMap((item) => (item.kind === "group" ? names(item.children) : [String(item.name || "").toLowerCase()]));

export function AppNotices({ cfg, set }) {
  const rules = { enabled: false, showText: true, badges: false, apps: [], ...cfg.appNotices };
  const active = rules.enabled || rules.badges;
  const [access, setAccess] = useState("allowed");
  const [sources, setSources] = useState([]);
  // Windows can take a while to answer; what changed meanwhile must stay.
  const latest = useRef(rules);
  latest.current = rules;
  const update = (patch) => set({ appNotices: { ...latest.current, ...patch } });
  // Apps join the list as they send something, and the permission can change
  // in Windows meanwhile.
  useEffect(() => {
    if (!active) return undefined;
    let alive = true;
    const look = async () => {
      if (document.hidden) return;
      const [state, list] = await Promise.all([dockApi.appNoticesAccess().catch(() => "unavailable"), dockApi.appNoticeSources().catch(() => [])]);
      if (alive) { setAccess(state || "unavailable"); setSources(list || []); }
    };
    void look();
    const timer = setInterval(look, REFRESH_MS);
    return () => { alive = false; clearInterval(timer); };
  }, [active]);
  const turn = async (key, on) => {
    if (on) setAccess(await dockApi.appNoticesAccess(true).catch(() => "unavailable") || "unavailable");
    update({ [key]: on });
  };
  // Windows knows an app by an id that is also where its icon is.
  const face = (app) => ({ ...app, path: `shell:AppsFolder\\${app.id}` });
  const pinned = new Set(names(cfg.pinned));
  const suggested = sources.filter((source) => pinned.has(source.name.toLowerCase()));
  const keep = ({ id, name }) => ({ id, name });
  return <SettingsSection icon="bell" title={t("appNotice.title")} hint={rules.enabled ? t("appNotice.windowsHint") : null}>
    <Toggle label={t("appNotice.toggle")} hint={t("appNotice.hint")} checked={rules.enabled} onChange={(on) => turn("enabled", on)} />
    <Toggle label={t("appNotice.badges")} hint={t("appNotice.badgesHint")} checked={rules.badges} onChange={(on) => turn("badges", on)} />
    {active && access !== "allowed" && <InfoBar severity="warning"
      action={access === "denied" && <button type="button" className="button" onClick={() => dockApi.launch("ms-settings:privacy-notifications", [])}>{t("appNotice.permit")}</button>}>
      {t(access === "denied" ? "appNotice.denied" : "appNotice.unavailable")}
    </InfoBar>}
    {rules.enabled && access === "allowed" && <>
      <Row label={t("appNotice.which")} hint={t("appNotice.whichHint")} stack>
        <AppPicker label={t("appNotice.which")} chosen={rules.apps.map(face)} options={sources.map(face)} suggested={suggested} empty={t("appNotice.nobody")}
          onAdd={(apps) => update({ apps: [...rules.apps, ...apps.map(keep)] })} onRemove={(app) => update({ apps: rules.apps.filter((item) => item.id !== app.id) })} />
      </Row>
      <Toggle label={t("appNotice.text")} hint={t("appNotice.textHint")} checked={rules.showText} onChange={(showText) => update({ showText })} />
    </>}
  </SettingsSection>;
}
