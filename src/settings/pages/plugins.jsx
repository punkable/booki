/* Other people's programs that add something to Booki. Each is a line with
   its name, what you gain, whether it is on, and the one thing to do next; who
   makes it, its licence and the rest open below. */
import { CollectorSettings } from "../collector-settings.jsx";
import { pluginError } from "../../plugin-errors.js";
import React, { useEffect, useId, useRef, useState } from "react";
import PLUGINS from "../../plugin-catalog.json";
import { widgetDisplayName, WIDGET_META } from "../../widgets-meta.js";
import { dock as dockApi, pickRgbProfile } from "../../api.js";
import { t } from "../../i18n.js";
import { dictatePin, isDictate, PARTNERS, partner } from "../../partners.js";
import { PLUGIN_WIDGETS, pinnedWidgetInstances } from "../../widget-integrations.js";
import { createPortal } from "react-dom";
import { Icon, PageHeader, useModalControls } from "../ui.jsx";

export const TERMS_URL = "https://github.com/punkable/booki/blob/main/TERMS.md";

/* In the order most people would want them. */
const TOOLS = [
  ["yt-dlp", "download"], ["winget", "refresh"], ["librehardwaremonitor", "thermometer"], ["headsetcontrol", "headphones"], ["openrgb", "lightbulb"],
];
const ACCENTS = { blip: "#2f7df6", hex: "#8b5cf6" };

/** One line: a face, its name, what you gain, its state and the next step. */
function PluginRow({ name, glyph, accent, gain, desc, on, action, error, children }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return <article className="card plugin-card" data-setting-label={name} data-open={open || undefined}>
    <div className="plugin-line">
      <button type="button" className="plugin-open" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        <span className="plugin-icon" style={{ "--widget-accent": accent }}><Icon name={glyph} /></span>
        <span className="plugin-text">
          <span className="plugin-gain">{name}{on && <span className="plugin-badge"><Icon name="check" />{on}</span>}</span>
          <span className="plugin-desc">{gain}</span>
        </span>
      </button>
      {action}
      <button type="button" className="button button-subtle plugin-chevron" tabIndex={-1} aria-hidden="true" onClick={() => setOpen(!open)}><Icon name="chevron-down" /></button>
    </div>
    {error && <p className="plugin-action-error" role="alert">{error}</p>}
    {open && <div className="plugin-more" id={id} role="region" aria-label={`${name}: ${t("plugins.details")}`}><p className="plugin-how">{desc}</p>{children}</div>}
  </article>;
}

/** An app of the person's own: found or not, never downloaded by Booki. */
function PartnerRow({ id, name, glyph, site, cfg, set, open, onState }) {
  const [state, setState] = useState({ installed: false, path: null });
  useEffect(() => {
    let live = true;
    const look = () => partner(id, { fresh: true }).then((now) => { if (live) setState(now); });
    look();
    // Coming back from installing it.
    window.addEventListener("focus", look);
    return () => { live = false; window.removeEventListener("focus", look); };
  }, [id]);
  useEffect(() => onState(id, state.installed), [id, state.installed, onState]);
  const pins = cfg?.pinned || [];
  const flat = pins.flatMap((pin) => [pin, ...(pin.children || [])]);
  const here = id === "hex" ? flat.some(isDictate) : flat.some((pin) => pin.path && pin.path === state.path);
  const add = () => set({ pinned: [...pins, id === "hex" ? dictatePin("") : { id: crypto.randomUUID(), kind: "app", name, path: state.path, args: [] }] });
  const action = !state.installed ? <button type="button" className="button" onClick={() => open(site)}>{t("plugins.get")}<Icon name="external" /></button>
    : !here && (id === "hex" || state.path) ? <button type="button" className="button button-accent" onClick={add}><Icon name="plus" />{t("plugins.addDock")}</button> : null;
  return <PluginRow name={name} glyph={glyph} accent={ACCENTS[id]} gain={t(`plugins.${id}.gain`)} desc={t(`plugins.${id}.desc`)} on={state.installed ? t("plugins.active") : ""} action={action}>
    <p>{t(`plugins.${id}.about`)}</p>
    <div className="plugin-actions"><button type="button" className="link plugin-source" onClick={() => open(site)}>{new URL(site).host}<Icon name="external" /></button></div>
  </PluginRow>;
}

/** An open-source tool Booki can download into its own folder. */
function ToolRow({ id, glyph, name, repo, source, external, license, open, cfg, set, companions, beforeInstall, onState }) {
  const [state, setState] = useState({ installed: false, version: null, source: null, outdated: false, latest: null });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [asking, setAsking] = useState(false);
  useEffect(() => onState(id, state.installed), [id, state.installed, onState]);
  const termsOk = (cfg?.pluginTerms || 0) >= 1;
  const refresh = () => dockApi.pluginStatus(id)
    .then((status) => setState({ installed: !!status?.installed, version: status?.version || null, source: status?.source || null, outdated: !!status?.outdated, latest: status?.latest || null }))
    .catch(() => {});
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { refresh(); }, [id]);
  const run = async (action) => {
    setBusy(true); setError("");
    try { await action(); } catch (e) { setError(pluginError(e)); }
    await refresh(); setBusy(false);
  };
  const install = () => run(async () => {
    // Rust reads the acceptance from the saved settings.
    if (beforeInstall && !(await beforeInstall())) throw new Error(t("status.saveError"));
    await dockApi.pluginInstall(id);
  });
  const widget = (PLUGIN_WIDGETS[id] || [])[0];
  const pinned = widget && pinnedWidgetInstances(cfg?.pinned, widget)[0];
  const add = () => set({ pinned: [...(cfg.pinned || []), { id: crypto.randomUUID(), kind: "widget", widget, name: widgetDisplayName(widget, t), path: "", args: [], style: {} }] });
  const ask = () => (termsOk ? install() : setAsking(true));
  const own = state.installed && !external && !["system", "shared"].includes(state.source);
  const action = !state.installed
    ? external ? <button type="button" className="button" onClick={() => open("ms-windows-store://pdp/?ProductId=9NBLGGH4NNS1")}>{t("plugins.appInstaller")}</button>
      : <button type="button" className="button" disabled={busy} onClick={ask}>{busy ? t("plugins.installing") : t("plugins.turnOn")}</button>
    : state.outdated ? <button type="button" className="button button-accent" disabled={busy} onClick={ask}><Icon name="download" />{busy ? t("plugins.installing") : t("plugins.update").replace("{v}", () => state.latest || "")}</button>
    : widget && !pinned && cfg ? <button type="button" className="button button-accent" aria-label={t("widgetFlow.addNamed").replace("{name}", () => widgetDisplayName(widget, t))} onClick={add}><Icon name="plus" />{t("plugins.addDock")}</button>
    : pinned ? <button type="button" className="button" aria-label={t("widgetFlow.configureNamed").replace("{name}", () => widgetDisplayName(widget, t))} onClick={() => dockApi.openWidgetSettings(pinned.id)}>{t("gallery.configure")}</button>
    : null;
  return <><PluginRow name={name} glyph={glyph} accent={WIDGET_META[widget]?.accent || "var(--accent)"} gain={t(`plugins.${id}.gain`)} desc={t(`plugins.${id}.desc`)}
    on={state.installed ? t(state.outdated ? "plugins.outdated" : "plugins.active") : ""} action={action} error={error}>
    <p>{[name, state.installed && state.version, license, t("plugins.by").replace("{repo}", () => repo)].filter(Boolean).join(" · ")}</p>
    {companions?.length > 0 && <p>{t("plugins.includes").replace("{list}", () => companions.map((c) => { const p = PLUGINS.find((x) => x.id === c); return p ? `${p.name} (${p.license})` : c; }).join(", "))}</p>}
    {external && <p>{t("plugins.winget.managed")}</p>}
    {state.source === "system" && <p>{t("plugins.onPcHint")}</p>}
    {state.source === "shared" && <p>{t("plugins.sharedHint")}</p>}
    {id === "librehardwaremonitor" && <p>{t("plugins.sensorWarning")}</p>}
    {id === "yt-dlp" && state.installed && <details className="collector-settings"><summary>{t("refine.collectorSettings")}</summary><CollectorSettings cfg={cfg} set={set} /></details>}
    <div className="plugin-actions">
      {state.installed && id === "openrgb" && <>
        <button type="button" className="button" disabled={busy} onClick={() => run(() => dockApi.pluginOpen(id))}>{t("system.open")}</button>
        <button type="button" className="button" disabled={busy} onClick={() => run(async () => { const path = await pickRgbProfile(); if (path) await dockApi.pluginOpen(id, path); })}>{t("plugins.profile")}</button>
      </>}
      {own && <button type="button" className="button" disabled={busy} onClick={() => run(() => dockApi.pluginUninstall(id))}>{t("plugins.remove")}</button>}
      <button type="button" className="link plugin-source" onClick={() => open(source || `https://github.com/${repo}`)}>{t("plugins.source")}<Icon name="external" /></button>
    </div>
  </PluginRow>
    {asking && <TermsDialog name={name} open={open} onClose={() => setAsking(false)} onAccept={() => { setAsking(false); set({ pluginTerms: 1 }, { flush: true }); void install(); }} />}
  </>;
}

/** What every plugin shares, said when it matters: at the first install. */
function TermsDialog({ name, open, onClose, onAccept }) {
  useModalControls(onClose);
  return createPortal(<div className="modal-scrim" onClick={onClose}>
    <div className="modal terms-dialog" role="dialog" aria-modal="true" aria-label={t("plugins.beforeInstall").replace("{name}", () => name)} onClick={(event) => event.stopPropagation()}>
      <header className="modal-head"><h2>{t("plugins.beforeInstall").replace("{name}", () => name)}</h2></header>
      <div className="modal-body">
        <p>{t("plugins.howItWorks")}</p>
        <p>{t("plugins.terms")} <button type="button" className="link" onClick={() => open(TERMS_URL)}>{t("plugins.termsLink")}</button></p>
      </div>
      <footer className="modal-foot">
        <button type="button" className="button" onClick={onClose}>{t("trash.cancel")}</button>
        <button type="button" className="button button-accent" data-initial-focus onClick={onAccept}>{t("plugins.acceptInstall")}</button>
      </footer>
    </div>
  </div>, document.body);
}

/** What is on comes first, whoever makes it; then what can be added. */
export function PluginsPage({ cfg, set, beforeInstall }) {
  const open = (url) => dockApi.launch(url);
  const [on, setOn] = useState({});
  const say = useRef((id, installed) => setOn((all) => (all[id] === installed ? all : { ...all, [id]: installed }))).current;
  const shared = { cfg, set, open, onState: say };
  const rows = [
    ...PARTNERS.map((app) => [app.id, <PartnerRow key={app.id} {...app} {...shared} />]),
    ...TOOLS.map(([id, glyph]) => [id, <ToolRow key={id} {...PLUGINS.find((plugin) => plugin.id === id)} glyph={glyph} beforeInstall={beforeInstall} {...shared} />]),
  ];
  const active = rows.filter(([id]) => on[id]), rest = rows.filter(([id]) => !on[id]);
  const head = (key, title, count) => <header key={key} className="section-head"><h2>{title}{count > 0 && <span className="count">{count}</span>}</h2></header>;
  // One list, so that a row that changes place is still the same row.
  const list = [
    ...(active.length ? [head("on", t("plugins.yours"), active.length)] : []), ...active.map(([, row]) => row),
    ...(rest.length ? [head("more", t("plugins.more"))] : []), ...rest.map(([, row]) => row),
  ];
  return <>
    <PageHeader glyph="plugins" title={t("plugins.title")}>{t("plugins.hint")}</PageHeader>
    <div className="plugin-list">{list}</div>
  </>;
}
