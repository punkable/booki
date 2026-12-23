/* System and About. System: language, startup, shortcuts, updates, profiles,
   privacy and reset. About: what Booki is, help, links and support. */
import React, { useEffect, useState } from "react";
import { dock as dockApi, pickSavePath } from "../../api.js";
import { t, curLang } from "../../i18n.js";
import { UpdatesCard } from "../updates.jsx";
import { ProfilesPage } from "../profiles.jsx";
import { AutoProfiles } from "../auto-profiles.jsx";
import { HotkeyInput, LANG_OPTIONS, ModifierPicker } from "../controls.jsx";
import { formatHotkey } from "../hotkey-labels.js";
import { CollapsibleSection, Icon, InfoBar, PageHeader, Row, Select, SettingsSection, Toggle } from "../ui.jsx";
import { isotype, appName, devEdition } from "../../brand-mark.js";

const REPO = "https://github.com/punkable/booki";
const CONTACT = "punkable@protonmail.com";
const DONATE = [
  { key: "btc", name: "Bitcoin", src: "/brand/svg/bitcoin.svg", addr: "bc1pltth9wcqnctc2nqa6he6puqpqs83a2rdkxhyk8gk53uvk6v2mnustsq7t3" },
  { key: "sol", name: "Solana", src: "/brand/svg/solana.svg", addr: "JCRkiVEm5sPBNnna1j16CRu5E4VeNWtoj6TThxmVFB4W" },
];
const FAQ = ["what", "data", "where", "smartscreen", "updates", "resources", "opensource", "uninstall"];

function Autostart({ cfg, set }) {
  const [on, setOn] = useState(!!cfg.autostart);
  useEffect(() => { dockApi.getAutostart().then((v) => setOn(!!v)).catch(() => {}); }, []);
  return <Toggle label={t("be.autostart")} hint={t("beh.autostartHint")} checked={on} onChange={async (value) => {
    setOn(value);
    await dockApi.setAutostart(value).catch(() => {});
    // Trust the registry, not our optimism.
    const real = !!(await dockApi.getAutostart().catch(() => value));
    setOn(real);
    set({ autostart: real });
  }} />;
}


/** Global shortcuts. Windows gives each combination to one app only, so say so
    when another one already has it instead of leaving a shortcut that does nothing. */
function Shortcuts({ cfg, set }) {
  const [taken, setTaken] = useState("");
  const say = (names) => setTaken(names.map((name) => formatHotkey(name, curLang())).join(", "));
  useEffect(() => { dockApi.hotkeysRefused().then(say).catch(() => {}); }, []);
  const apply = async (patch) => {
    const next = { ...cfg, ...patch };
    set(patch);
    setTaken("");
    try {
      await dockApi.applyHotkeys(next.hotkey || "", next.positionHotkeys !== false, next.hotkeyModifier || "Alt", next.launcherHotkey ?? "Ctrl+Alt+Space");
    } catch (error) {
      const names = String(error?.message ?? error).split(": ").slice(1).join(": ").split(", ").filter(Boolean);
      if (names.length) say(names); else setTaken("?");
    }
  };
  return <SettingsSection icon="keyboard" title={t("tab.shortcuts")}>
    {taken && <InfoBar severity="warning">{t("sc.taken").replace("{keys}", () => taken)}</InfoBar>}
    <Row label={t("sc.toggle")} hint={t("sc.global")}>
      <HotkeyInput value={cfg.hotkey} onChange={(hotkey) => apply({ hotkey })} />
    </Row>
    <Row label={t("sc.launcher")} hint={t("sc.launcherHint")}>
      <HotkeyInput label={t("sc.launcher")} value={cfg.launcherHotkey ?? "Ctrl+Alt+Space"} onChange={(launcherHotkey) => apply({ launcherHotkey })} />
    </Row>
    <Toggle label={t("sc.positions")} checked={cfg.positionHotkeys !== false} onChange={(positionHotkeys) => apply({ positionHotkeys })} />
    {cfg.positionHotkeys !== false && <Row label={t("sc.posMod")} hint={t("sc.posHint").replaceAll("{mod}", formatHotkey(cfg.hotkeyModifier || "Alt", curLang()))}>
      <ModifierPicker cfg={cfg} onChange={(hotkeyModifier) => apply({ hotkeyModifier })} />
    </Row>}
  </SettingsSection>;
}

function Diagnostics() {
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true); setStatus("");
    try {
      const path = await pickSavePath("booki-diagnostics.json");
      if (path) { await dockApi.exportDiagnostics(path); setStatus(t("overhaul.exported")); }
    } catch (_) { setStatus(t("overhaul.failed")); }
    finally { setBusy(false); }
  };
  return <Row label={t("overhaul.diagnostics")} hint={<span role="status">{status || t("overhaul.diagnosticsHint")}</span>}>
    <button type="button" className="button" disabled={busy} onClick={save}>{t("ap.export")}</button>
  </Row>;
}

function Donate() {
  const [copied, setCopied] = useState("");
  const copy = async (entry) => {
    try { await navigator.clipboard.writeText(entry.addr); setCopied(entry.key); setTimeout(() => setCopied(""), 1600); } catch (_) {}
  };
  return DONATE.map((entry) => <Row key={entry.key} stack label={<span className="donate-name"><img src={entry.src} alt="" width="20" height="20" />{entry.name}</span>}
    hint={<code className="selectable">{entry.addr}</code>}>
    <button type="button" className="button" onClick={() => copy(entry)}>{copied === entry.key ? t("ab.copied") : t("ab.copy")}</button>
  </Row>);
}

function ResetButton({ onReset }) {
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return undefined;
    const timer = setTimeout(() => setArmed(false), 4000);
    return () => clearTimeout(timer);
  }, [armed]);
  return <button type="button" className={"button" + (armed ? " button-danger" : "")} onClick={() => {
    if (!armed) return setArmed(true);
    setArmed(false);
    onReset();
  }}>{armed ? t("ab.resetConfirm") : t("act.reset")}</button>;
}

export function SystemPage({ cfg, set, store }) {
  return <>
    <PageHeader glyph="settings" title={t("overhaul.system")}>{t("system.pageHint")}</PageHeader>

    <SettingsSection icon="settings" title={t("gen.title")}>
      <Row label={t("ap.language")} hint={t("gen.langHint")}>
        <Select label={t("ap.language")} value={cfg.language || "system"} onChange={(v) => set({ language: v })}
          options={LANG_OPTIONS.map((o) => ({ value: o.value, label: o.key ? t(o.key) : o.label }))} />
      </Row>
      <Autostart cfg={cfg} set={set} />
      <Toggle label={t("guide.title")} checked={cfg.homeTips !== false} onChange={(homeTips) => set({ homeTips })} />
    </SettingsSection>

    <Shortcuts cfg={cfg} set={set} />

    <SettingsSection icon="refresh" title={t("ab.updates")} hint={t("premium.updateExplanation")}>
      <UpdatesCard beforeApply={store.prepareConfigOperation} />
    </SettingsSection>

    <section className="ui-group-wrap profiles-wrap"><ProfilesPage embedded cfg={cfg} set={set} onApply={store.applyProfile} beforeSnapshot={store.prepareConfigOperation} onImport={store.importProfile} /></section>

    <AutoProfiles cfg={cfg} set={set} />

    <SettingsSection icon="shield" title={t("system.privacy")} hint={t("faq.fact.net")}>
      <Toggle label={t("gen.captureVisible")} hint={t("gen.captureVisibleHint")} checked={!!cfg.captureVisible} onChange={(v) => set({ captureVisible: v })} />
      <Toggle label={t("gen.ctxMenu")} hint={t("gen.ctxMenuHint")} checked={cfg.contextMenu !== false} onChange={(v) => set({ contextMenu: v })} />
      <Row label={t("faq.link.data")} hint={<code>{devEdition ? "%APPDATA%\u005cBooki Dev" : "%APPDATA%\u005cBooki"}</code>}><button type="button" className="button" onClick={() => dockApi.openDataDir().catch(() => {})}>{t("system.open")}</button></Row>
      <Diagnostics />
    </SettingsSection>

    <SettingsSection icon="alert-triangle" title={t("ab.danger")}>
      <Row label={t("act.reset")} hint={t("ab.resetHint")}><ResetButton onReset={store.reset} /></Row>
    </SettingsSection>
  </>;
}

/** About: what Booki is, what changed, where to get help, and how to support it. */
export function AboutPage({ version, onWhatsNew }) {
  const open = (url) => dockApi.launch(url);
  return <>
    <PageHeader glyph="info" title={t("ab.title")}>{t("ab.tagline")}</PageHeader>
    <SettingsSection icon="info" title={t("ab.title")}>
      <div className="about">
        <img className="about-logo" src={isotype} alt="" />
        <div className="about-text">
          <span className="about-name">{appName} <span className="about-version">v{version || "…"}</span></span>
          <span className="about-tagline">{t("ab.tagline")}</span>
        </div>
        <button type="button" className="button" onClick={onWhatsNew}>{t("ab.whatsNew")}</button>
      </div>
      <div className="link-row">
        <button type="button" className="link" onClick={() => open(REPO)}>{t("faq.link.repo")}<Icon name="external" /></button>
        <button type="button" className="link" onClick={() => open(`${REPO}/issues`)}>{t("faq.link.issues")}<Icon name="external" /></button>
        <button type="button" className="link" onClick={() => open(`${REPO}/blob/main/LICENSE`)}>{t("faq.link.license")}<Icon name="external" /></button>
        <button type="button" className="link" onClick={() => open(`mailto:${CONTACT}`)}>{CONTACT}<Icon name="external" /></button>
      </div>
    </SettingsSection>

    <CollapsibleSection title={t("faq.title")} hint={t("faq.intro")}>
      {FAQ.map((key) => <details className="faq-item" key={key}><summary>{t(`faq.q.${key}`)}<Icon name="chevron-down" /></summary><p>{t(`faq.a.${key}`)}</p></details>)}
    </CollapsibleSection>

    <CollapsibleSection title={t("ab.free")} hint={t("ab.donateHint").replace(/\s*[:：]\s*$/, "")}><Donate /></CollapsibleSection>

  </>;
}
