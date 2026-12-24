/* Home: your dock on a little desktop, what it is set to at a glance, and
   what changed in this version. Every tile leads to where it is changed. */
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { curLang, t } from "../../i18n.js";
import { pinnedKeys, pathKey } from "../../dock/app-candidates.js";
import { countContent, LAYOUT_SCENARIOS } from "../../dock/layout-model.js";
import { activeFinish, glassEffect } from "../../surface.js";
import { resolveNotchMode } from "../../notch-mode.js";
import { currentRelease } from "../../release-notes.js";
import { DockIdeas } from "../dock-ideas.jsx";
import { DockPreview } from "../dock-preview.jsx";
import { activityState } from "../../live-state.js";
import { ActivityList } from "../activity-list.jsx";
import { Icon, InfoBar, PageHeader, SettingsSection } from "../ui.jsx";
import { useReading } from "../use-reading.js";

const NOTCH_LABELS = { attached: "be.notchModeAttached", floating: "be.notchModeFloating", smart: "be.notchModeSmart" };

function QuickTile({ glyph, hue, label, value, onClick }) {
  return <button type="button" className="quick-tile" style={{ "--hue": hue }} onClick={onClick}>
    <Icon name={glyph} className="quick-icon" />
    <span className="quick-text"><span className="quick-label">{label}</span><span className="quick-value">{value}</span></span>
    <Icon name="chevron-right" className="quick-chev" />
  </button>;
}

const SETUP_DISMISSED = "booki.homeSetupDismissed";
const readDismissed = () => { try { return localStorage.getItem(SETUP_DISMISSED) === "1"; } catch (_) { return false; } };

/* First steps for a new dock: bring in the apps you already use and start
   with Windows. It disappears once both are done, or when dismissed. */
function SetupCard({ cfg, set, apps, navigate }) {
  const [autostart, setAutostart] = useState(null);
  const [frequent, setFrequent] = useState([]);
  const [busy, setBusy] = useState(false);
  const [startFailed, setStartFailed] = useState(false);
  const [dismissed, setDismissed] = useState(readDismissed);
  useEffect(() => { dockApi.getAutostart().then((v) => setAutostart(!!v)).catch(() => setAutostart(false)); }, []);
  useEffect(() => {
    if (cfg.usageRecommendationsEnabled === false) { setFrequent([]); return; }
    let alive = true;
    dockApi.frequentApps(12).then((rows) => { if (alive) setFrequent(Array.isArray(rows) ? rows : []); }).catch(() => {});
    return () => { alive = false; };
  }, [cfg.usageRecommendationsEnabled]);
  const keys = pinnedKeys(cfg.pinned);
  const fresh = frequent.filter((app) => app.path && !keys.has(pathKey(app.path))).slice(0, 6);
  const appsDone = apps >= 3;
  if (dismissed || autostart === null || (appsDone && autostart)) return null;
  const addFrequent = () => {
    set({ pinned: [...cfg.pinned, ...fresh.map((app) => ({ id: crypto.randomUUID(), kind: "app", name: app.name, path: app.path, args: [] }))] });
  };
  const toggleStart = async () => {
    setBusy(true);
    await dockApi.setAutostart(true).catch(() => {});
    const real = !!(await dockApi.getAutostart().catch(() => false));
    setAutostart(real); set({ autostart: real }); setBusy(false);
    setStartFailed(!real);
  };
  const dismiss = () => { setDismissed(true); try { localStorage.setItem(SETUP_DISMISSED, "1"); } catch (_) {} };
  return <section className="card setup-card" aria-labelledby="setup-title">
    <header className="setup-head">
      <h2 id="setup-title">{t("setup.title")}</h2>
      <button type="button" className="icon-button setup-dismiss" aria-label={t("setup.dismiss")} title={t("setup.dismiss")} onClick={dismiss}><Icon name="x" /></button>
    </header>
    <ol className="setup-steps">
      <li data-done={appsDone}>
        <Icon name={appsDone ? "check" : "app"} className="setup-icon" />
        <span className="setup-text"><strong>{t("setup.appsTitle")}</strong><span>{appsDone ? t("setup.appsDone") : fresh.length ? t("setup.appsFrequent").replace("{n}", String(fresh.length)) : t("setup.appsHint")}</span></span>
        {!appsDone && <span className="setup-actions">
          {fresh.length > 0 && <button type="button" className="button button-accent" onClick={addFrequent}><Icon name="plus" />{t("setup.addFrequent")}</button>}
          <button type="button" className="button" onClick={() => navigate("apps")}>{t("setup.pickApps")}</button>
        </span>}
      </li>
      <li data-done={!!autostart}>
        <Icon name={autostart ? "check" : "power"} className="setup-icon" />
        <span className="setup-text"><strong>{t("be.autostart")}</strong><span>{autostart ? t("setup.startDone") : t("setup.startHint")}</span></span>
        {!autostart && <span className="setup-actions"><button type="button" className="button button-accent" disabled={busy} onClick={toggleStart}>{t("setup.startOn")}</button></span>}
        {startFailed && <InfoBar severity="error">{t("plugins.failed")}</InfoBar>}
      </li>
    </ol>
  </section>;
}

/* What Booki costs on this PC right now: the dock, and apart from it the web
   view of this very window, which would make it look heavier than it is. Hidden where it can't be measured. */
function UsageCard() {
  const [usage, setUsage] = useState(null);
  useEffect(() => {
    let alive = true;
    const poll = () => {
      if (document.visibilityState !== "visible") return;
      dockApi.appUsage().then((u) => { if (alive) setUsage(u || null); }, () => {});
    };
    poll();
    const timer = setInterval(poll, 4000);
    return () => { alive = false; clearInterval(timer); };
  }, []);
  if (!usage) return null;
  const fmt = (n) => n.toLocaleString(curLang(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const cpu = usage.cpu < 0.1 ? `< ${fmt(0.1)}` : fmt(usage.cpu);
  return <section className="card home-usage" aria-live="off">
    <Icon name="zap" className="home-usage-icon" />
    <div className="home-usage-text">
      <strong>{t("home.usageTitle")}</strong>
      <span>{t("home.usageHint")}</span>
    </div>
    <div className="home-usage-figures">
      <span><strong>{usage.dockMb.toLocaleString(curLang())}</strong> MB {t("home.usageDock")}</span>
      {usage.windowMb > 0 && <span><strong>{usage.windowMb.toLocaleString(curLang())}</strong> MB {t("home.usageWindow")}</span>}
      <span><strong>{cpu}</strong> % {t("home.usageCpu")}</span>
    </div>
  </section>;
}

function Guide({ counts, navigate, set, toDock }) {
  const [index, setIndex] = useState(0);
  const tips = [
    ["guide.widget", "overhaul.addWidget", "widgets:add"],
    ["guide.group", "overhaul.apps", "apps"],
    ["guide.finish", "finish.title", "dock"],
  ];
  const start = !counts.widgets ? 0 : counts.apps >= 2 && !counts.groups ? 1 : 2;
  const [message, action, route] = tips[(start + index) % tips.length];
  return <aside className="card home-guide" aria-label={t("guide.title")}>
    <img src="/brand/svg/isotype.svg" alt="" width="42" height="42" />
    <span className="guide-copy" aria-live="polite">{t(message)}</span>
    <button type="button" className="button" onClick={route === "dock" ? toDock("finish.title", "appearance") : () => navigate(route)}>{t(action)}</button>
    <button type="button" className="icon-button" onClick={() => setIndex(index + 1)} title={t("guide.next")} aria-label={t("guide.next")}><Icon name="chevron-right" /></button>
    <button type="button" className="icon-button" onClick={() => set({ homeTips: false })} title={t("guide.hide")} aria-label={t("guide.hide")}><Icon name="x" /></button>
  </aside>;
}

export function HomePage({ cfg, set, navigate, reveal, onSelect, onWhatsNew }) {
  const counts = countContent(cfg.pinned);
  const scenario = LAYOUT_SCENARIOS.find((s) => s.id === (cfg.autoHideMode || "smart"));
  const release = currentRelease();
  // A new dock starts by filling it: its first steps go before its settings.
  const isNew = counts.apps < 3;
  const isEmpty = counts.apps + counts.widgets + counts.groups === 0;
  const setup = <SetupCard cfg={cfg} set={set} apps={counts.apps} navigate={navigate} />;
  const recent = (useReading(activityState) || []).filter((entry) => Date.now() - entry.at < 3 * 86400000).slice(0, 2);
  // Each tile opens the Dock page at the control it summarises.
  const toDock = (key, tab = "dock") => () => (reveal ? reveal(tab, key) : navigate(tab));
  return <>
    <PageHeader title={t("overhaul.home")} meta={
        <div className="home-actions">
          <button type="button" className="button" onClick={() => navigate("widgets:add")}><Icon name="widgets" />{t("overhaul.addWidget")}</button>
          <button type="button" className="button button-accent" onClick={() => navigate("apps")}><Icon name="plus" />{t("premium.addApps")}</button>
        </div>
    }>{t("overhaul.welcome")}</PageHeader>

    <div className="home-workspace">
    <section className="card home-hero" aria-label={t("overhaul.preview")}>
      <DockPreview cfg={cfg} large stage actual onSelect={counts.apps + counts.widgets + counts.groups > 0 ? onSelect : undefined} />
      {!isEmpty && <div className="home-hero-bar">
        {/* Label then count, so "1" never needs a plural in five languages. */}
        <div className="home-stats">
          <button type="button" onClick={() => navigate("apps")}>{t("overhaul.apps")} <strong>{counts.apps}</strong></button>
          <button type="button" onClick={() => navigate("widgets")}>{t("tab.widgets")} <strong>{counts.widgets}</strong></button>
          <button type="button" onClick={() => navigate("apps")}>{t("overhaul.groups")} <strong>{counts.groups}</strong></button>
        </div>
      </div>}
    </section>
    {isNew && setup}
    <h2 className="ui-group-title home-subtitle">{t("home.atGlance")}</h2>
    <div className="quick-grid">
      <QuickTile glyph="eye" hue="#6b69d6" label={t("beh.hide")} value={t({ off: "beh.never", smart: "beh.covered", edge: "beh.idle" }[scenario?.id] || "beh.covered")} onClick={toDock("dock.behavior")} />
      <QuickTile glyph="palette" hue="#c36a35" label={t("finish.title")} value={{ mica: "Mica", acrylic: "Acrylic", translucent: t("material.translucent") }[glassEffect(cfg)] || t(`finish.${activeFinish(cfg)}`)} onClick={toDock("finish.title", "appearance")} />
      <QuickTile glyph="sun" hue="#ba6427" label={t("ap.theme")} value={t(`theme.${cfg.theme || "system"}`)} onClick={toDock("ap.theme", "appearance")} />
      <QuickTile glyph="dock" hue="#007a79" label={t("be.position")} value={t(`edge.${cfg.edge || "bottom"}`)} onClick={toDock("be.position")} />
      <QuickTile glyph="notch" hue="#8764b8" label={t("be.notchMode")} value={t(NOTCH_LABELS[resolveNotchMode(cfg)])} onClick={() => reveal("notch", "beh.hidden")} />
      <QuickTile glyph="grid" hue="#29766b" label={t("ap.iconSize")} value={`${cfg.iconSize ?? 48} px`} onClick={toDock("ap.iconSize", "appearance")} />
    </div>

    </div>
    {!isNew && cfg.homeTips !== false && <Guide toDock={toDock} counts={counts} navigate={navigate} set={set} />}
    {!isNew && setup}

    <DockIdeas cfg={cfg} set={set} />

    {recent.length > 0 && <SettingsSection icon="clock" title={t("activity.title")} className="home-recent">
      <ActivityList cfg={cfg} set={set} entries={recent} />
      <button type="button" className="ui-row ui-disclosure" onClick={() => navigate("notices")}><span className="ui-row-text"><span className="ui-row-label">{t("home.allActivity")}</span></span><Icon name="chevron-right" className="ui-chev" /></button>
    </SettingsSection>}

    <div className="home-pair">
      <UsageCard />
      <section className="card whats-new">
        <span className="whats-new-badge">v{release.version}</span>
        <div className="whats-new-text"><strong>{t("cl.title")}</strong><span>{release.headline}</span></div>
        <button type="button" className="button" onClick={onWhatsNew}>{t("ab.whatsNew")}</button>
      </section>
    </div>
  </>;
}
