/* Adding to the dock: a search, and a click on what is wanted. The dialog
   stays open, so several things go in one after another. */
import React, { useState } from "react";
import { createPortal } from "react-dom";
import { dock, pickAppFile, pickFolder } from "../api.js";
import { t } from "../i18n.js";
import { identitiesOf, pathKey, pinnedKeys, shelve } from "../dock/app-candidates.js";
import { launcherMemory } from "../dock/launcher-memory.js";
import { mkPin } from "../pins.js";
import { AppIcon } from "./app-icon.jsx";
import { useAppShelf } from "./app-shelf.js";
import { Icon, useModalControls } from "./ui.jsx";

const TABS = [["apps", "apps.tabApps"], ["folders", "apps.tabFolders"], ["web", "apps.web"]];
const pinOf = ({ name, path }) => ({ id: crypto.randomUUID(), kind: "app", name, path, args: [] });

export function AppCard({ app, onAdd, onHide, revision }) {
  return <li className="app-card" data-added={app.pinned || undefined}>
    <button type="button" disabled={app.pinned} aria-label={`${t(app.pinned ? "add.added" : "workspace.addApp")}: ${app.name}`} title={app.name} onClick={() => onAdd(pinOf(app))}>
      <AppIcon path={app.path} name={app.name} revision={revision} />
      <span className="app-card-name">{app.name}</span>
      <Icon name={app.pinned ? "check" : "plus"} className="app-card-state" />
    </button>
    {onHide && <button type="button" className="app-card-hide" aria-label={`${t("premium.hideSuggestion")}: ${app.name}`} title={t("premium.hideSuggestion")} onClick={() => onHide(app)}><Icon name="x" /></button>}
  </li>;
}

function Folders({ taken, onAdd, onError }) {
  const [known, setKnown] = useState([]);
  React.useEffect(() => { let live = true; dock.knownFolders().then((rows) => { if (live) setKnown(rows || []); }).catch(() => {}); return () => { live = false; }; }, []);
  const pick = async () => { try { const path = await pickFolder(); if (path) onAdd(mkPin(path, "folder")); } catch { onError(); } };
  return <ul className="folder-cards">
    {known.map(([key, path]) => { const added = taken(path); return <li key={key}><button type="button" disabled={added} aria-label={`${t(added ? "add.added" : "workspace.addApp")}: ${t(`kf.${key}`)}`} onClick={() => onAdd({ ...pinOf({ name: t(`kf.${key}`), path }), kind: "folder" })}>
      <Icon name="folder" /><span>{t(`kf.${key}`)}</span><Icon name={added ? "check" : "plus"} className="app-card-state" /></button></li>; })}
    <li><button type="button" onClick={pick}><Icon name="folder-plus" /><span>{t("apps.addFolder")}</span></button></li>
  </ul>;
}

function Site({ onAdd, onError }) {
  const [url, setUrl] = useState(""), [name, setName] = useState(""), [busy, setBusy] = useState(false);
  const add = async (event) => {
    event.preventDefault();
    if (busy || !url.trim()) return;
    try {
      const raw = url.trim();
      const site = new URL(/^[a-z][a-z\d+.-]*:/i.test(raw) && !/^[^/]+:\d+/.test(raw) ? raw : "https://" + raw);
      if (!["https:", "http:"].includes(site.protocol) || !site.hostname) throw new Error("unsupported");
      setBusy(true);
      // Its icon is a nicety: without one the site is added all the same.
      const favicon = await dock.fetchFavicon(site.href).catch(() => null);
      onAdd({ ...pinOf({ name: name.trim() || site.hostname, path: site.href }), ...(favicon ? { icon: favicon } : {}) });
      setUrl(""); setName("");
    } catch { onError(); } finally { setBusy(false); }
  };
  return <form className="add-site" onSubmit={add}>
    <input type="text" inputMode="url" className="text-field" aria-label={t("apps.webPlaceholder")} placeholder={t("apps.webPlaceholder")} value={url} onChange={(event) => setUrl(event.target.value)} />
    <input className="text-field" aria-label={t("apps.webName")} placeholder={t("apps.webName")} value={name} maxLength={100} onChange={(event) => setName(event.target.value)} />
    <button type="submit" className="button button-accent" disabled={busy || !url.trim()}>{t(busy ? "overhaul.loading" : "apps.webAdd")}</button>
  </form>;
}

/** `into` is the group things are added to, or "" for the dock. */
export function AddAppsDialog({ cfg, set, into, setInto, onAdd, onClose }) {
  useModalControls(onClose);
  const { shelf, loading, failed, revision, load } = useAppShelf();
  const [tab, setTab] = useState("apps");
  const [query, setQuery] = useState("");
  const [problem, setProblem] = useState("");
  const groups = cfg.pinned.filter((item) => item.kind === "group");
  const found = shelve(shelf, cfg.pinned, query, { ignored: cfg.ignoredAppSuggestions });
  const fail = () => setProblem(t("overhaul.failed"));
  const add = (pin) => { setProblem(""); onAdd(pin); };
  const hide = (app) => set({ ignoredAppSuggestions: [...new Set([...(cfg.ignoredAppSuggestions || []), pathKey(app.path)])].slice(-256) });
  const cards = (apps, onHide) => <ul className="app-cards">{apps.map((app) => <AppCard key={app.key} app={app} onAdd={add} onHide={onHide} revision={revision} />)}</ul>;
  const section = (title, apps, onHide) => apps.length > 0 && <section><h3>{title}</h3>{cards(apps, onHide)}</section>;
  const nothing = !found.frequent.length && !found.running.length && !found.installed.length && !found.utilities.length;
  const browse = async () => { try { const path = await pickAppFile(); if (path) add(mkPin(path)); } catch { fail(); } };
  const keys = pinnedKeys(cfg.pinned, identitiesOf(shelf));
  return createPortal(<div className="modal-scrim" onClick={onClose}>
    <div className="modal add-apps" role="dialog" aria-modal="true" aria-label={t("library.title")} onClick={(event) => event.stopPropagation()}>
      <header className="modal-head">
        <h2>{t("library.title")}</h2>
        <button type="button" className="icon-button" aria-label={t("stack.close")} title={t("stack.close")} onClick={onClose}><Icon name="x" /></button>
      </header>
      <div className="add-apps-tools">
        <label className="search-field"><Icon name="search" /><input type="search" data-initial-focus aria-label={t("apps.search")} placeholder={t("apps.search")} value={query}
          onChange={(event) => { setQuery(event.target.value); setTab("apps"); }} onKeyDown={(event) => { if (event.key === "Escape" && query) { event.preventDefault(); event.stopPropagation(); setQuery(""); } }} /></label>
        {groups.length > 0 && <label className="add-apps-into"><span>{t("library.addingTo")}</span><select className="text-field" value={into} onChange={(event) => setInto(event.target.value)}><option value="">{t("tab.dock")}</option>{groups.map((item) => <option key={item.id} value={item.id}>{item.name || t("group.new")}</option>)}</select></label>}
      </div>
      <div className="add-apps-tabs" role="tablist" aria-label={t("workspace.sources")}>{TABS.map(([id, label]) => <button key={id} type="button" role="tab" aria-selected={tab === id} onClick={() => { setTab(id); setQuery(""); }}>{t(label)}</button>)}</div>
      <div className="modal-body" role="tabpanel">
        {problem && <p role="alert" className="add-apps-problem">{problem}</p>}
        {tab === "folders" && <Folders taken={(path) => keys.has(shelf.keys[path] || pathKey(path))} onAdd={add} onError={fail} />}
        {tab === "web" && <Site onAdd={add} onError={fail} />}
        {tab === "apps" && <>
          {failed && <p role="alert" className="add-apps-problem">{t("overhaul.partialApps")} <button type="button" className="link" onClick={() => load(true)}>{t("focus.retry")}</button></p>}
          {loading && nothing && <ul className="app-cards" aria-hidden="true">{Array.from({ length: 12 }, (_, index) => <li key={index} className="app-card is-waiting" />)}</ul>}
          {section(t("add.frequent"), found.frequent, hide)}
          {section(t("add.running"), found.running)}
          {section(t("add.all"), found.installed)}
          {!loading && !failed && nothing && <p className="empty" role="status">{t("add.none")}</p>}
          {found.utilities.length > 0 && <details className="add-apps-more" open={!!query.trim() || undefined}><summary>{t("design.systemApps")}<span className="count">{found.utilities.length}</span></summary>{cards(found.utilities)}</details>}
          {!query && <details className="add-apps-more"><summary>{t("premium.suggestionSettings")}</summary>
            <label><input type="checkbox" checked={cfg.usageRecommendationsEnabled !== false} onChange={async (event) => { await set({ usageRecommendationsEnabled: event.target.checked }, { flush: true }); load(); }} />{t("premium.localRecommendations")}</label>
            <p><button type="button" className="button" onClick={() => set({ ignoredAppSuggestions: [] })}>{t("premium.restoreSuggestions")}</button>
              <button type="button" className="button" onClick={async () => { try { await dock.clearUsage(); launcherMemory.clear(); await load(); } catch { fail(); } }}>{t("premium.clearHistory")}</button></p>
          </details>}
        </>}
      </div>
      <footer className="modal-foot">
        <button type="button" className="button button-subtle" disabled={loading} onClick={() => load(true)}><Icon name="refresh" />{t("apps.refresh")}</button>
        <button type="button" className="button button-subtle" onClick={browse}><Icon name="file" />{t("add.browse")}</button>
        <button type="button" className="button button-accent" onClick={onClose}>{t("library.done")}</button>
      </footer>
    </div>
  </div>, document.body);
}
