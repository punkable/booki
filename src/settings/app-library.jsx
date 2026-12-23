import React, { useEffect, useMemo, useRef, useState } from 'react';
import { dock } from '../api.js';
import { t } from '../i18n.js';
import { candidateSections, pinnedKeys, pathKey, appKey, appCategory } from '../dock/app-candidates.js';
import { launcherMemory } from '../dock/launcher-memory.js';
import { PIN_DRAG_TYPE } from '../pins.js';
import { Icon } from './ui.jsx';

export function AppIcon({ path, name, revision }) {
  const [src, setSrc] = useState(null); const ref = useRef(null);
  useEffect(() => {
    let alive = true; setSrc(null);
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect(); if (!path) return; dock.appIcon(path).then((uri) => { if (alive) setSrc(uri); }).catch(() => {});
    }, { root: ref.current?.closest('.settings-main') || null, rootMargin: '400px 0px' });
    if (ref.current) observer.observe(ref.current);
    return () => { alive = false; observer.disconnect(); };
  }, [path, revision]);
  return <span className="app-library-icon" ref={ref}>{src ? <img src={src} alt="" onError={() => setSrc(null)} /> : <span className="app-library-monogram" aria-hidden="true">{(name || "?").trim().charAt(0).toUpperCase()}</span>}</span>;
}
const walkPaths = (items) => items.flatMap((i) => [i.path, ...walkPaths(i.children || [])]).filter(Boolean);
export function AppLibrary({ cfg, set, listInstalled, browseFile, browseFolder, addCandidates, onInspect, onIdentities, destination, webPanel }) {
  const [data, setData] = useState({ groups: [], running: [], used: [], folders: [], identities: {} });
  const [filter, setFilter] = useState('all');
  const [query, setQuery] = useState(''); const [loading, setLoading] = useState(true);
  const [failed, setFailed] = useState([]); const [page, setPage] = useState(0);
  const [selected, setSelected] = useState({}); const [message, setMessage] = useState('');
  const generation = useRef(0);
  const [iconRevision, setIconRevision] = useState(0);
  // A background reload (window focus, catalog change) keeps the page and
  // skips the loading flash; only a fresh load starts at page 1.
  const load = async (refresh = false, background = false) => {
    const seq = ++generation.current; setFailed([]);
    if (!background) { setLoading(true); setPage(0); }
    if (refresh) { dock.invalidateIcons(); setIconRevision(value => value + 1); }
    const sourceNames = ['groups', 'running', 'used', 'folders'];
    const deadline = (promise) => {
      let timer;
      return Promise.race([Promise.resolve(promise), new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('App source timed out')), 10000); })]).finally(() => clearTimeout(timer));
    };
    const sources = [listInstalled(refresh), dock.listWindows(), cfg.usageRecommendationsEnabled === false ? Promise.resolve([]) : dock.frequentApps(50), dock.knownFolders()];
    const result = await Promise.allSettled(sources.map((source, index) => deadline(source).then((rows) => {
      if (seq === generation.current) setData((current) => ({ ...current, [sourceNames[index]]: Array.isArray(rows) ? rows : [] }));
      return rows;
    })));
    if (seq !== generation.current) return;
    const value = (i) => result[i].status === 'fulfilled' && Array.isArray(result[i].value) ? result[i].value : [];
    const next = { groups: value(0), running: value(1), used: value(2), folders: value(3) };
    const paths = [...new Set([...next.groups.flatMap((g) => g.items.map((i) => i.path)), ...next.running.map((w) => w.exe), ...next.used.map((u) => u.path), ...walkPaths(cfg.pinned)])];
    const identities = await deadline(dock.appIdentities(paths)).then((v) => v || {}).catch(() => ({})); if (seq !== generation.current) return;
    onIdentities?.(identities);
    setData({ ...next, identities }); setFailed(result.map((r, i) => r.status === 'rejected' ? i : -1).filter((i) => i >= 0)); setLoading(false);
  };
  // Reloads only when the recommendations switch flips; bumping the live
  // generation on cleanup is what drops a load still in flight.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { load(); return () => { generation.current++; }; }, [cfg.usageRecommendationsEnabled]);
  const reload = useRef(load); reload.current = load;
  useEffect(() => {
    let disposed = false, unlisten, catalogTimer;
    dock.onSystemChange('catalog', () => { clearTimeout(catalogTimer); catalogTimer = setTimeout(() => { if (!disposed) reload.current(true, true); }, 500); }).then((stop) => { if (disposed) stop(); else unlisten = stop; }).catch(() => {});
    const onFocus = () => reload.current(false, true);
    window.addEventListener('focus', onFocus);
    return () => { disposed = true; clearTimeout(catalogTimer); unlisten?.(); window.removeEventListener('focus', onFocus); };
  }, []);
  const keys = useMemo(() => pinnedKeys(cfg.pinned, data.identities), [cfg.pinned, data.identities]);
  const sections = useMemo(() => candidateSections({ ...data, used: (cfg.usageRecommendationsEnabled === false ? [] : data.used).filter((u) => !(cfg.ignoredAppSuggestions || []).includes(pathKey(u.path))) }, keys, query, data.identities), [data, keys, query, cfg.ignoredAppSuggestions, cfg.usageRecommendationsEnabled]);
  const installed = sections.installed.filter(item => appCategory(item, data.identities) === 'apps');
  const add = (candidates) => {
    const addedKeys = pinnedKeys(cfg.pinned, data.identities);
    const fresh = candidates.filter((c) => { const key = appKey(c, data.identities); if (addedKeys.has(key)) return false; addedKeys.add(key); return true; });
    if (!fresh.length) return;
    if (addCandidates) { addCandidates(fresh); setSelected({}); setMessage(t('add.added')); return; }
    set({ pinned: [...cfg.pinned, ...fresh.map((c) => ({ id: crypto.randomUUID(), kind: c.kind === 'folder' ? 'folder' : 'app', name: c.name, path: c.path, args: c.args || [] }))] });
    setSelected({}); setMessage(t('add.added'));
  };
  const cards = (candidates, suggestions = false) => <div className="app-library-grid">{candidates.map((c) => <div className="app-library-choice" key={appKey(c, data.identities)}>
    <button type="button" aria-label={`${onInspect ? t("next.inspector") : t("premium.selectApp")}: ${c.name}`} aria-pressed={onInspect ? undefined : !!selected[appKey(c, data.identities)]}
      className={'app-library-card' + (c.pinned ? ' pinned' : '') + (selected[appKey(c, data.identities)] ? ' chosen' : '')} title={c.path}
      // Without an inspector (the Add apps dialog), a click picks the app for
      // "Add selected"; its + adds it straight away.
      onClick={() => { if (onInspect) onInspect(c); else if (!c.pinned) setSelected((prev) => ({ ...prev, [appKey(c, data.identities)]: prev[appKey(c, data.identities)] ? null : c })); }}
      draggable={!c.pinned} onDragStart={(event) => { event.dataTransfer.effectAllowed = 'copy'; event.dataTransfer.setData(PIN_DRAG_TYPE, JSON.stringify({ id: crypto.randomUUID(), kind: 'app', name: c.name, path: c.path, args: c.args || [] })); }}>
      <AppIcon path={c.path} name={c.name} revision={iconRevision} /><span>{c.name}</span>
    </button>
    <button type="button" className="app-library-add-action" disabled={c.pinned} aria-label={`${c.pinned ? t("add.added") : t("workspace.addApp")}: ${c.name}`} onClick={() => add([c])}><Icon name={c.pinned ? 'check' : 'plus'} /></button>
    {!c.pinned && <input type="checkbox" aria-label={`${t('premium.selectApp')}: ${c.name}`} checked={!!selected[appKey(c, data.identities)]} onChange={(e) => setSelected((prev) => ({ ...prev, [appKey(c, data.identities)]: e.target.checked ? c : null }))} />}
    {suggestions && <button type="button" className="suggestion-dismiss" aria-label={`${t('premium.hideSuggestion')}: ${c.name}`} onClick={() => set({ ignoredAppSuggestions: [...new Set([...(cfg.ignoredAppSuggestions || []), pathKey(c.path)])].slice(-256) })}><Icon name="x" /></button>}
  </div>)}</div>;
  const chosen = Object.values(selected).filter((c) => c && !keys.has(appKey(c, data.identities)));
  const PAGE_SIZE = 36;
  // The list can shrink under a kept page (an app uninstalled meanwhile).
  const shownPage = Math.min(page, Math.max(0, Math.ceil(installed.length / PAGE_SIZE) - 1));
  const searching = !!query.trim();
  const showAll = searching || filter === 'all';
  const panel = searching ? 'apps' : filter;
  return <section aria-label={t('workspace.library')} className="app-library-section">
    {/* Top to bottom, in the order you decide: where it goes, what kind of
        thing, then narrow it down. */}
    <header className="library-header">
      <div className="library-heading">
        <h2>{t('library.title')}</h2>
        <p>{t('library.hint')}</p>
      </div>
      {destination}
    </header>
    <div className="app-library-filters" role="tablist" aria-label={t('workspace.sources')}>
      {[['all', 'apps.tabApps'], ['frequent', 'add.frequent'], ['running', 'add.running'], ['folders', 'apps.tabFolders'], ...(webPanel ? [['web', 'apps.web']] : [])].map(([value, key]) => <button type="button" role="tab" key={value} aria-selected={!searching && filter === value} onClick={() => { setFilter(value); setQuery(''); setPage(0); }}>{t(key)}</button>)}
    </div>
    <div className="app-library-tools">
      <span className="app-library-search"><Icon name="search" />
        <input type="search" aria-label={t('apps.search')} placeholder={t('apps.search')} value={query} onChange={(e) => { setQuery(e.target.value); setPage(0); }} />
        <button type="button" className="library-refresh" aria-label={t('apps.refresh')} title={t('apps.refresh')} disabled={loading} onClick={() => load(true)}><Icon name="refresh" /></button>
      </span>
      {browseFile && <button type="button" className="button library-browse" onClick={browseFile}><Icon name="file" />{t('add.browse')}</button>}
    </div>
    <div role="status" aria-live="polite">{message}</div>
    {chosen.length > 0 && <div className="app-library-selection"><button className="button button-accent" onClick={() => add(chosen)}>{t('premium.addSelected')} ({chosen.length})</button><button className="button" onClick={() => setSelected({})}>{t('trash.cancel')}</button></div>}
    {loading && <p className="muted" role="status">{t('overhaul.loading')}</p>}
    <>
      {failed.length > 0 && <p role="alert">{t('overhaul.partialApps')}</p>}
      {(showAll || filter === 'frequent') && sections.frequent.length > 0 && <><h3 className="app-library-heading">{t('add.frequent')}</h3>{cards(sections.frequent, true)}</>}
      {!searching && filter === 'frequent' && !sections.frequent.length && <p className="muted">{t('overhaul.noUsage')}</p>}
      {(showAll || filter === 'running') && sections.running.length > 0 && <><h3 className="app-library-heading">{t('add.running')}</h3>{cards(sections.running)}</>}
      {!searching && filter === 'running' && !sections.running.length && <p className="muted">{t('add.none')}</p>}
      {showAll && <>
        <h3 className="app-library-heading">{t('add.all')} <span>{installed.length}</span></h3>
        {cards(installed.slice(shownPage * PAGE_SIZE, (shownPage + 1) * PAGE_SIZE))}
        {!installed.length && !sections.utilities.length && !sections.frequent.length && !sections.running.length && !loading && !failed.includes(0) && <p className="muted">{t('add.none')}</p>}
        {installed.length > PAGE_SIZE && <div className="app-library-pager"><button className="button" disabled={shownPage === 0} onClick={() => setPage(shownPage - 1)}>{t('stack.previous')}</button><span>{shownPage + 1} / {Math.ceil(installed.length / PAGE_SIZE)}</span><button className="button" disabled={(shownPage + 1) * PAGE_SIZE >= installed.length} onClick={() => setPage(shownPage + 1)}>{t('stack.next')}</button></div>}
      </>}
      {showAll && sections.utilities.length > 0 && <details key={searching ? "search-tools" : "tools"} open={searching || undefined} className="app-library-utilities"><summary>{t('design.systemApps')} <span>{sections.utilities.length}</span></summary>{cards(sections.utilities)}</details>}
      {panel === 'folders' && <div className="app-library-folders-wrap"><div className="app-library-folders">{data.folders.map(([key, path]) => <button key={key} disabled={keys.has(data.identities[path] || pathKey(path))} className="app-library-folder" onClick={() => add([{kind:'folder', name:t(`kf.${key}`), path, args:[]}])}><Icon name="folder" /><span>{t(`kf.${key}`)}</span></button>)}
        {browseFolder && <button type="button" className="app-library-folder browse" onClick={browseFolder}><Icon name="folder-plus" /><span>{t('apps.addFolder')}</span></button>}
      </div></div>}
      {panel === 'web' && <div className="app-library-web">{webPanel}</div>}
    </>
    <details className="app-library-privacy"><summary>{t('premium.suggestionSettings')}</summary>
      <label><input type="checkbox" checked={cfg.usageRecommendationsEnabled !== false} onChange={(e) => set({ usageRecommendationsEnabled: e.target.checked })} />{t('premium.localRecommendations')}</label>
      <button className="button" onClick={() => set({ ignoredAppSuggestions: [] })}>{t('premium.restoreSuggestions')}</button>
      <button className="button" onClick={async () => { try { await dock.clearUsage(); launcherMemory.clear(); await load(); setMessage(t('premium.historyCleared')); } catch (_) { setMessage(t('overhaul.failed')); } }}>{t('premium.clearHistory')}</button>
    </details>
  </section>;
}
