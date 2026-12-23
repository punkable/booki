/* Learning: what Booki has understood of how this PC is used, said plainly,
   what it does with it, and how to make it forget. */
import React, { useCallback, useEffect, useState } from "react";
import { dock as dockApi, invoke } from "../../api.js";
import { launcherMemory } from "../../dock/launcher-memory.js";
import { curLang, t } from "../../i18n.js";
import { suggestionState } from "../../live-state.js";
import { AppIcon } from "../app-icon.jsx";
import { InfoBar, PageHeader, Row, SettingsSection, Toggle } from "../ui.jsx";
import { useReading } from "../use-reading.js";

const NOTHING = { days: 0, hours: [], pairs: [], dismissed: 0 };
const hour = (value) => new Date(2000, 0, 1, value).toLocaleTimeString(curLang(), { hour: "numeric", minute: "2-digit" });
const fill = (key, values) => Object.entries(values).reduce((text, [name, value]) => text.replace(`{${name}}`, () => value), t(key));

export function LearningPage({ cfg, set }) {
  const [found, setFound] = useState(NOTHING);
  const [armed, setArmed] = useState(false);
  const [note, setNote] = useState(null); // { severity, text }
  const next = useReading(suggestionState);
  const learns = cfg.usageRecommendationsEnabled !== false;
  const look = useCallback(() => invoke("learned").then((value) => setFound(value || NOTHING)).catch(() => {}), []);
  useEffect(() => { void look(); }, [look]);
  useEffect(() => {
    if (!armed) return undefined;
    const timer = setTimeout(() => setArmed(false), 4000);
    return () => clearTimeout(timer);
  }, [armed]);
  const act = async (work, text) => {
    try { await work(); setNote({ severity: "success", text }); await look(); }
    catch (_) { setNote({ severity: "error", text: t("overhaul.failed") }); }
  };
  const forget = () => {
    if (!armed) return setArmed(true);
    setArmed(false);
    return act(async () => { await dockApi.clearUsage(); await dockApi.notchForget(); launcherMemory.clear(); }, t("premium.historyCleared"));
  };
  const known = found.hours.length + found.pairs.length > 0;
  const hidden = found.dismissed + (cfg.ignoredAppSuggestions || []).length;
  return <>
    <PageHeader title={t("learn.title")} glyph="lightbulb">{t("learn.hint")}</PageHeader>
    {note && <InfoBar severity={note.severity} onClose={() => setNote(null)} closeLabel={t("setup.dismiss")}>{note.text}</InfoBar>}
    <SettingsSection icon="lightbulb" title={t("learn.section")}>
      <Toggle label={t("learn.on")} hint={t("learn.onHint")} checked={learns} onChange={(on) => set({ usageRecommendationsEnabled: on })} />
      {learns && <Toggle label={t("learn.next")} hint={t("learn.nextHint")} checked={cfg.suggestNext !== false} onChange={(on) => set({ suggestNext: on })} />}
      <Toggle label={t("notchPage.learn")} hint={t("notchPage.learnHint")} checked={cfg.notchLive?.learn !== false} onChange={(learn) => set({ notchLive: { ...cfg.notchLive, learn } })} />
      <Toggle label={t("guide.title")} checked={cfg.homeTips !== false} onChange={(homeTips) => set({ homeTips })} />
    </SettingsSection>
    {learns && <SettingsSection icon="sparkles" title={t("learn.known")}>
      {next && cfg.suggestNext !== false && <div className="learn-now"><AppIcon path={next.path} name={next.name} />
        <span className="activity-text"><strong>{fill("learn.now", { name: next.name })}</strong><span>{next.after ? fill("suggest.after", { name: next.after }) : t("suggest.hour")}</span></span></div>}
      {known ? <ul className="learn-grid">
        {found.hours.map(([name, path, at]) => <li key={path}><AppIcon path={path} name={name} /><span className="activity-text"><strong>{name}</strong><span>{fill("learn.hour", { time: hour(at) })}</span></span></li>)}
        {found.pairs.map(([before, after, path]) => <li key={`${before}>${after}`}><AppIcon path={path} name={after} /><span className="activity-text"><strong>{after}</strong><span>{fill("learn.after", { name: before })}</span></span></li>)}
      </ul> : <p className="activity-empty">{fill(found.days ? "learn.soon" : "learn.nothing", { n: String(found.days) })}</p>}
    </SettingsSection>}
    <SettingsSection icon="shield" title={t("learn.privacy")} hint={t("learn.privacyHint")}>
      {hidden > 0 && <Row label={t("learn.hidden")} hint={fill("learn.hiddenHint", { n: String(hidden) })}>
        <button type="button" className="button" onClick={() => act(async () => { await invoke("suggestions_restore"); await set({ ignoredAppSuggestions: [] }); }, t("learn.restored"))}>{t("learn.restore")}</button></Row>}
      <Row label={t("learn.forget")} hint={t("learn.forgetHint")}>
        <button type="button" className={"button" + (armed ? " button-danger" : "")} onClick={forget}>{armed ? t("learn.forgetSure") : t("premium.clearHistory")}</button></Row>
    </SettingsSection>
  </>;
}
