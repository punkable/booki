/* Notices: what Booki did on its own, which of its notices may interrupt, and
   the ones of other apps. */
import React from "react";
import { invoke } from "../../api.js";
import { t } from "../../i18n.js";
import { activityState } from "../../live-state.js";
import { ActivityList } from "../activity-list.jsx";
import { AppNotices } from "../app-notices.jsx";
import { PageHeader, SettingsSection, Toggle, ToggleTiles } from "../ui.jsx";
import { useReading } from "../use-reading.js";

const KINDS = [["downloads", "download", true], ["devices", "headphones", true], ["ai", "agent-working", true], ["updates", "refresh", false]];

export function NoticesPage({ cfg, set }) {
  const entries = (useReading(activityState) || []);
  const kinds = cfg.notices || {};
  return <>
    <PageHeader title={t("notices.title")} glyph="bell">{t("notices.hint")}</PageHeader>
    <SettingsSection icon="bell" title={t("notices.own")}>
      <ToggleTiles items={KINDS.map(([key, glyph, usual]) => ({ key, glyph, label: t(`notices.${key}`), checked: kinds[key] ?? usual, onChange: (on) => set({ notices: { ...kinds, [key]: on } }) }))} />
      <Toggle label={t("presence.criticalPower")} hint={t("notices.critical")} checked={cfg.notchLive?.criticalPower !== false} onChange={(criticalPower) => set({ notchLive: { ...cfg.notchLive, criticalPower } })} />
    </SettingsSection>
    <SettingsSection icon="clock" title={t("activity.title")} desc={t("activity.desc")}>
      {entries.length ? <ActivityList cfg={cfg} set={set} entries={entries} /> : <p className="activity-empty">{t("activity.empty")}</p>}
      {entries.length > 0 && <div className="activity-foot"><button type="button" className="button button-subtle" onClick={() => invoke("activity_clear").catch(() => {})}>{t("activity.clear")}</button></div>}
    </SettingsSection>
    <AppNotices cfg={cfg} set={set} />
  </>;
}
