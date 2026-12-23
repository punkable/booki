/* Booki Settings: a sidebar with dedicated pages and a search box.
   State lives in settings/store.js; each page is its own module. */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { appName, devEdition, isotype } from "./brand-mark.js";
import { createRoot } from "react-dom/client";
import { dock as dockApi, onShowChangelog, onShowTab } from "./api.js";
import { t } from "./i18n.js";
import { icon } from "./icons.js";
import { showBookiMenu } from "./native-context-menu.js";
import { isTextEditor } from "./dock/context-menu.js";
import { useSettingsStore } from "./settings/store.js";
import { findSettings, SEARCH_PARENT } from "./settings/search.js";
import { NativeBackdrop } from "./settings/native-backdrop.jsx";
import { RecoveryNotice } from "./settings/recovery-notice.jsx";
import { InfoBar } from "./settings/ui.jsx";
import { SettingsBoundary } from "./settings/error-boundary.jsx";
import { ChangelogModal } from "./settings/changelog.jsx";
import { HomePage } from "./settings/pages/home.jsx";
import { DockPage } from "./settings/pages/dock.jsx";
import { AppearancePage } from "./settings/pages/appearance.jsx";
import { NotchPage } from "./settings/pages/notch.jsx";
import { NoticesPage } from "./settings/pages/notices.jsx";
import { AssistantPage } from "./settings/pages/assistant.jsx";
import { LearningPage } from "./settings/pages/learning.jsx";
import { WidgetsPage } from "./settings/pages/widgets.jsx";
import { AppsPage } from "./settings/pages/apps.jsx";
import { PluginsPage } from "./settings/pages/plugins.jsx";
import { AboutPage, SystemPage } from "./settings/pages/system.jsx";
import { ProfilesPage } from "./settings/profiles.jsx";
import { useDesktop } from "./settings/use-desktop.js";
import { enableFluentSelects } from "./fluent-select.js";
enableFluentSelects();
import { enableFluentTooltips } from "./fluent-tooltip.js";
enableFluentTooltips();
import { watchLongTasks } from "./long-tasks.js";
watchLongTasks("settings");

// Pages by what someone comes to do: [group, [id, label, glyph, colour][]].
const GROUPS = [
  ["", [["home", "overhaul.home", "home", "#c8763a"]]],
  ["nav.yours", [
    ["apps", "overhaul.appsFolders", "folder", "#2f74d0"],
    ["widgets", "tab.widgets", "widgets", "#7b5cc9"],
    ["dock", "tab.dock", "dock", "#0c8387"],
    ["notch", "notch.section", "notch", "#5b61c4"],
    ["appearance", "tab.appearance", "palette", "#c2487f"],
    ["profiles", "tab.profiles", "copy", "#2c7a9c"],
  ]],
  ["nav.helps", [
    ["assistant", "assist.title", "sparkles", "#8a55c8"],
    ["notices", "notices.title", "bell", "#cf6a1c"],
    ["learning", "learn.title", "lightbulb", "#a97a08"],
    ["plugins", "plugins.title", "plugins", "#3a8a4d"],
  ]],
  ["nav.booki", [
    ["system", "overhaul.system", "settings", "#66707d"],
    ["about", "ab.title", "info", "#a8683a"],
  ]],
];
const PAGES = GROUPS.flatMap(([, pages]) => pages);
const PAGE_IDS = PAGES.map(([id]) => id);
const HUES = Object.fromEntries(PAGES.map(([id, , , hue]) => [id, hue]));
/** Pages from older builds (the dock, saved state, search) → where they live now. */
const MOVED = { autohide: "dock", general: "system", shortcuts: "system", faq: "about", clipboard: "widgets" };
const pageOf = (id) => (PAGE_IDS.includes(id) ? id : MOVED[id] || null);

function Search({ onChoose }) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef(null);
  const results = useMemo(() => findSettings(query), [query]);
  const open = !!query.trim();
  useEffect(() => setActive(0), [query]);
  useEffect(() => {
    const focus = (e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); input.current?.focus(); } };
    window.addEventListener("keydown", focus);
    return () => window.removeEventListener("keydown", focus);
  }, []);
  const choose = (result) => { if (!result) return; setQuery(""); onChoose(result); };
  const onKeyDown = (e) => {
    if (e.key === "Escape" && query) { e.preventDefault(); e.stopPropagation(); setQuery(""); return; }
    if (!results.length) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setActive((i) => (i + (e.key === "ArrowDown" ? 1 : -1) + results.length) % results.length);
    } else if (e.key === "Enter") { e.preventDefault(); choose(results[active]); }
  };
  return <div className="search">
    <span className="search-glyph" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icon("search") }} />
    <input ref={input} type="search" placeholder={t("search.placeholder")} value={query} role="combobox" aria-autocomplete="list"
      aria-label={t("search.placeholder")} aria-expanded={open} aria-controls={open ? "settings-search-results" : undefined}
      aria-activedescendant={open && results[active] ? `settings-search-${results[active].key}` : undefined}
      onChange={(e) => setQuery(e.target.value)} onKeyDown={onKeyDown} />
    {open && <div id="settings-search-results" className="search-results" role="listbox">
      {results.map((result, index) => <button key={result.key} id={`settings-search-${result.key}`} type="button" role="option"
        aria-selected={index === active} onClick={() => choose(result)}>
        <span>{result.label}</span><span className="search-page">{result.tabLabel}</span>
      </button>)}
      {!results.length && <p className="search-none">{t("search.none")}</p>}
    </div>}
  </div>;
}

/** Scroll to and highlight the setting a search result points at. */
function useRevealSetting(page, target) {
  useEffect(() => {
    if (!target) return undefined;
    let frame, timer;
    const byLabel = (label) => [...document.querySelectorAll("[data-setting-label]")].find((el) => el.dataset.settingLabel === label);
    // A row hidden by another setting falls back to the control that shows it.
    const find = () => {
      let el = byLabel(target.label);
      for (let key = SEARCH_PARENT[target.key]; !el && key; key = SEARCH_PARENT[key]) el = byLabel(t(key));
      return el;
    };
    frame = requestAnimationFrame(() => {
      // Open only the collapsed groups that contain the target.
      for (let parent = find()?.parentElement; parent; parent = parent.parentElement) {
        if (parent.matches("details")) parent.open = true;
        if (parent.classList.contains("ui-collapsible")) parent.querySelector(':scope > .ui-group > .ui-disclosure[aria-expanded="false"]')?.click();
      }
      frame = requestAnimationFrame(() => {
        const el = find();
        if (!el) return;
        el.scrollIntoView({ block: "center", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
        el.classList.add("search-target");
        el.querySelector("input, select, button")?.focus({ preventScroll: true });
        timer = setTimeout(() => el.classList.remove("search-target"), 2500);
      });
    });
    return () => { cancelAnimationFrame(frame); clearTimeout(timer); };
  }, [page, target]);
}

function App() {
  const store = useSettingsStore();
  const closeRef = useRef(store.close);
  closeRef.current = store.close;
  const { cfg, set, saveState, configConflict, closeError } = store;
  const main = useRef(null);
  const desk = useDesktop();
  const [version, setVersion] = useState(null);
  const [showChangelog, setShowChangelog] = useState(false);
  const [searchTarget, setSearchTarget] = useState(null);
  const [focusedPin, setFocusedPin] = useState(null);
  const [targetVisit, setTargetVisit] = useState(0);
  const [startAdding, setStartAdding] = useState(false);
  const [page, setPageRaw] = useState(() => {
    try { return pageOf(localStorage.getItem("booki.lastTab")) || "home"; } catch (_) { return "home"; }
  });
  const navigate = (id) => {
    const widgetId = id?.startsWith("widget:") ? decodeURIComponent(id.slice(7)) : null;
    // "widgets:add" opens Widgets at its library.
    const adding = id === "widgets:add";
    const next = widgetId || adding ? "widgets" : pageOf(id) || "home";
    setFocusedPin(widgetId);
    setStartAdding(adding);
    setTargetVisit((visit) => visit + 1);
    // A search result already revealed belongs to that visit; without this,
    // coming back to its page would scroll and focus it again.
    setSearchTarget(null);
    setPageRaw(next);
    try { localStorage.setItem("booki.lastTab", next); } catch (_) {}
    requestAnimationFrame(() => { if (main.current) main.current.scrollTop = 0; });
  };
  useRevealSetting(page, searchTarget);

  useEffect(() => {
    dockApi.appVersion().then(setVersion).catch(() => {});
    // The dock can ask for "What's new" or a page, before or after this window exists.
    dockApi.takePendingChangelog().then((v) => v && setShowChangelog(true)).catch(() => {});
    const showTab = () => dockApi.takePendingTab().then((tab) => tab && navigate(tab)).catch(() => {});
    showTab();
    const unlisten = [onShowChangelog(() => setShowChangelog(true)), onShowTab(showTab)];
    // Pinned icons are <img>; a native drag would let Windows save a stray .png.
    const noDrag = (e) => { if (!e.target.closest('[draggable="true"]')) e.preventDefault(); };
    window.addEventListener("dragstart", noDrag);
    return () => { unlisten.forEach((p) => p.then((un) => un?.())); window.removeEventListener("dragstart", noDrag); };
  }, []);

  // Escape closes the dialog first, then the window.
  useEffect(() => {
    const onKey = (e) => {
      if (e.defaultPrevented || e.key !== "Escape") return;
      if (showChangelog) setShowChangelog(false);
      else closeRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [showChangelog]);

  // A close problem is reported at the top of the page; bring it into view.
  useEffect(() => { if (closeError && main.current) main.current.scrollTop = 0; }, [closeError]);

  if (!cfg && store.loadError) return <div className="settings"><aside className="sidebar" /><main className="settings-main">
    <div className="page"><section className="settings-recovery settings-load-error" role="alert">
      <p>{t("settings.loadError")}</p>
      <button type="button" className="button button-accent" autoFocus onClick={store.retryLoad}>{t("focus.retry")}</button>
    </section></div>
  </main></div>;
  if (!cfg) return <div className="settings" aria-busy="true"><aside className="sidebar" /><main className="settings-main">
    <div className="page settings-loading"><span className="settings-spinner" aria-hidden="true" /><p>{t("overhaul.loading")}</p></div>
  </main></div>;

  const select = (item) => { navigate(item.kind === "widget" ? "widgets" : "apps"); setFocusedPin(item.id); };
  const pageProps = { cfg, set, focusedPin };
  return <div className="settings">
    <aside className="sidebar">
      <div className="brand">
        <img src={isotype} alt="" />
        <img className="brand-word only-light" src="/brand/svg/logoonlytextblack.svg" alt={appName} />
        <img className="brand-word only-dark" src="/brand/svg/logoonlytextwhite.svg" alt={appName} />
        {devEdition && <span className="brand-dev">Dev</span>}
        {version && <span className="brand-version">v{version}</span>}
      </div>
      <Search onChoose={(result) => { navigate(result.tab); setSearchTarget(result); }} />
      <nav className="nav" aria-label={t("nav.label")}>
        {GROUPS.map(([group, pages]) => <div key={group} className="nav-group" role="group" aria-label={group ? t(group) : undefined}>
          {group && <span className="nav-heading" aria-hidden="true">{t(group)}</span>}
          {pages.map(([id, label, glyph, hue]) => <button key={id} type="button" className="nav-item" style={{ "--page-hue": hue }} aria-current={page === id ? "page" : undefined} onClick={() => navigate(id)}>
            <span className="nav-icon" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icon(glyph) }} />
            <span>{t(label)}</span>
          </button>)}
        </div>)}
      </nav>
      <div className="sidebar-foot">
        <button type="button" className="nav-item nav-quit" onClick={async () => { if (await store.settled()) dockApi.quit(); }}>
          <span className="nav-icon" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icon("exit") }} /><span>{t("act.quit")}</span>
        </button>
      </div>
    </aside>
    <main ref={main} className="settings-main" style={desk ? { "--desk": desk } : undefined}>
      <div className={"page page-" + page} style={{ "--page-hue": HUES[page] }}>
        <p className={"save-status is-" + saveState} role="status" aria-live="polite">
          {configConflict ? "" : saveState === "saving" ? t("status.saving") : saveState === "saved" ? t("status.saved") : saveState === "error" ? t("status.saveError") : ""}
        </p>
        {configConflict && <InfoBar severity="warning" className="conflict-error" action={<>
          <button type="button" className="button" onClick={() => store.resolveConfigConflict(true)}>{t("workspace.keepMine")}</button>
          <button type="button" className="button" onClick={() => store.resolveConfigConflict(false)}>{t("workspace.useOther")}</button></>}>{t("workspace.conflict")}</InfoBar>}
        {closeError === "failed" && <InfoBar severity="error" className="close-error" action={
          <button type="button" className="button" onClick={() => store.close()}>{t("focus.retry")}</button>}>{t("workspace.closeFailed")}</InfoBar>}
        {closeError === "unsaved" && <InfoBar severity="warning" className="close-error" action={<>
          <button type="button" className="button" onClick={() => store.close()}>{t("focus.retry")}</button>
          <button type="button" className="button" onClick={() => store.close({ discard: true })}>{t("workspace.closeDiscard")}</button></>}>{t("workspace.closeUnsaved")}</InfoBar>}
        <NativeBackdrop cfg={cfg} />
        <RecoveryNotice revision={cfg.revision} onProfiles={() => navigate("profiles")} onStartFresh={store.startFresh} />
        <div key={page} className="page-enter">
        <SettingsBoundary key={page} onHome={() => navigate("home")}>
          {page === "home" && <HomePage cfg={cfg} set={set} navigate={navigate} reveal={(tab, key) => { navigate(tab); setSearchTarget({ key, tab, label: t(key) }); }} onSelect={select} onWhatsNew={() => setShowChangelog(true)} />}
          {page === "dock" && <DockPage {...pageProps} />}
          {page === "appearance" && <AppearancePage {...pageProps} />}
          {page === "notch" && <NotchPage {...pageProps} navigate={navigate} />}
          {page === "widgets" && <WidgetsPage key={targetVisit} {...pageProps} navigate={navigate} startAdding={startAdding} />}
          {page === "apps" && <AppsPage key={targetVisit} {...pageProps} />}
          {page === "plugins" && <PluginsPage cfg={cfg} set={set} beforeInstall={store.settled} />}
          {page === "notices" && <NoticesPage cfg={cfg} set={set} />}
          {page === "assistant" && <AssistantPage cfg={cfg} set={set} />}
          {page === "learning" && <LearningPage cfg={cfg} set={set} />}
          {page === "profiles" && <ProfilesPage cfg={cfg} set={set} store={store} />}
          {page === "system" && <SystemPage {...pageProps} store={store} />}
          {page === "about" && <AboutPage version={version} onWhatsNew={() => setShowChangelog(true)} />}
        </SettingsBoundary>
        </div>
      </div>
    </main>
    {showChangelog && <ChangelogModal onClose={() => setShowChangelog(false)} />}
  </div>;
}

const settingsRoot = import.meta.hot?.data.settingsRoot || createRoot(document.getElementById("root"));
settingsRoot.render(<SettingsBoundary><App /></SettingsBoundary>);
if (import.meta.hot) import.meta.hot.dispose((data) => { data.settingsRoot = settingsRoot; });

// Text fields keep their editing commands; everything else gets Booki's menu.
document.addEventListener("contextmenu", (event) => { if (!isTextEditor(event.target)) showBookiMenu(event); });
