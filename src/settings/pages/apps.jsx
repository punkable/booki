/* Apps & folders: everything on the dock, in its order. */
import React, { useEffect, useRef, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { matchScore, shelve } from "../../dock/app-candidates.js";
import { canMergeKind, findPin, groupPins, movePinBy, pinsKey, placePin, placePins, removePin, settingsPin, sortPins, ungroupPin, updatePin } from "../../pins.js";
import { AddAppsDialog, AppCard } from "../add-apps.jsx";
import { useAppShelf } from "../app-shelf.js";
import { PinHotkey } from "../controls.jsx";
import { DockList } from "../dock-list.jsx";
import { DockPreview } from "../dock-preview.jsx";
import { listRows } from "../dock-list-model.js";
import { IconPickerModal } from "../icon-picker.jsx";
import { Menu } from "../menu.jsx";
import { pinLabel } from "../pin-names.js";
import { GroupHead, PinPage } from "../pin-page.jsx";
import { BreadcrumbHeader, Icon, InfoBar, PageHeader } from "../ui.jsx";

const newPin = (kind, name = "") => ({ id: crypto.randomUUID(), kind, name, path: "", args: [] });

/** Which pinned files are no longer where they were. */
function useMissing(pinned) {
  const [missing, setMissing] = useState(new Set());
  const files = pinned.flatMap((item) => [item, ...(item.children || [])]).filter((item) => ["app", "folder"].includes(item.kind) && item.path);
  const key = files.map((item) => `${item.id}|${item.path}`).join("\n");
  const now = useRef(files); now.current = files;
  useEffect(() => {
    let live = true;
    const asked = now.current;
    if (!asked.length) { setMissing(new Set()); return undefined; }
    dockApi.pathsExist(asked.map((item) => item.path)).then((there) => { if (live) setMissing(new Set(asked.filter((_, index) => there?.[index] === false).map((item) => item.id))); }).catch(() => {});
    return () => { live = false; };
  }, [key]);
  return missing;
}

export function AppsPage({ cfg, set, focusedPin }) {
  const [openId, setOpenId] = useState(focusedPin || null); // the pin whose page is shown
  // What a group holds is seen from the start.
  const [unfolded, setUnfolded] = useState(() => new Set(cfg.pinned.filter((item) => item.kind === "group").map((item) => item.id)));
  const [chosen, setChosen] = useState([]);
  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(null); // the group being added to, "" for the dock
  const [picking, setPicking] = useState(null);
  const [naming, setNaming] = useState(null);
  const [undo, setUndo] = useState(null);
  const [error, setError] = useState("");
  const latest = useRef(cfg); latest.current = cfg;
  const missing = useMissing(cfg.pinned);
  const searching = !!query.trim();
  const { shelf } = useAppShelf(true);

  const pins = () => latest.current.pinned;
  const commit = (next) => {
    const before = pins();
    if (next === before || pinsKey(next) === pinsKey(before)) return;
    setUndo({ before, after: pinsKey(next) });
    set({ pinned: next }); setError("");
  };
  const page = openId ? findPin(cfg.pinned, openId) : null;
  const change = (patch, typing = false) => { const next = updatePin(pins(), page.id, patch); if (typing) set({ pinned: next }); else commit(next); };
  const open = (item) => {
    if (item.kind === "widget") { dockApi.openWidgetSettings(item.id); return; }
    if (item.kind === "separator") return;
    setChosen([]); setOpenId(item.id);
  };
  // The list is drawn anew on return, so focus finds the row by its pin.
  const back = () => {
    const id = openId;
    setOpenId(null); setChosen([]); setNaming(null);
    requestAnimationFrame(() => document.querySelector(`.dock-list [data-pin-id="${CSS.escape(id || "")}"] .dock-row-main`)?.focus());
  };
  const remove = (ids) => {
    commit(ids.reduce((next, id) => removePin(next, id), pins()));
    setChosen([]); if (ids.includes(openId)) setOpenId(null);
  };
  const outOf = (groupId) => pins()[pins().findIndex((item) => item.id === groupId) + 1]?.id;
  const takeOut = (ids, groupId) => { commit(placePins(pins(), ids, { beforeId: outOf(groupId) })); setChosen([]); };
  const intoGroup = (ids, groupId) => { commit(placePins(pins(), ids, { groupId })); setChosen([]); };
  const makeGroup = (ids) => {
    const group = newPin("group", t("group.new"));
    // Members of other groups join too: first out to the bar, then together.
    const loose = ids.reduce((next, id) => (next.some((item) => item.id === id) ? next : placePin(next, findPin(next, id), {})), pins());
    const next = ids.length ? groupPins(loose, ids, group) : [...pins(), { ...group, children: [] }];
    if (next === loose) return;
    commit(next); setChosen([]); setNaming(group.id); setOpenId(group.id);
  };
  const add = (pin) => commit(placePin(pins(), pin, { groupId: adding || undefined }));
  const step = (item, by) => {
    commit(movePinBy(pins(), item.id, by));
    requestAnimationFrame(() => document.querySelector(`.dock-list [data-pin-id="${CSS.escape(item.id)}"] .dock-row-main`)?.focus());
  };
  const move = (ids, to) => {
    commit(placePins(pins(), ids, { groupId: to.groupId || undefined, beforeId: to.beforeId || undefined }));
    setChosen([]);
  };
  const sort = async (by) => {
    // Rust knows what is used most; its list tells each app by what it launches.
    const list = by === "used" ? await dockApi.appShelf().catch(() => null) : null;
    const places = new Map(list?.apps.filter((app) => app.used != null).map((app) => [app.key, app.used]));
    const rankOf = (item) => item.kind === "group" ? Math.min(...(item.children || []).map(rankOf), Infinity) : places.get(list?.keys[item.path]) ?? Infinity;
    commit(sortPins(pins(), by, { nameOf: pinLabel, rankOf }));
  };
  const menuFor = (item, groupId) => {
    const row = groupId ? findPin(cfg.pinned, groupId)?.children || [] : cfg.pinned;
    const at = row.findIndex((other) => other.id === item.id);
    const groups = canMergeKind(item.kind) ? cfg.pinned.filter((other) => other.kind === "group" && other.id !== groupId) : [];
    const place = (beforeId) => () => commit(placePins(pins(), [item.id], { groupId: groupId || undefined, beforeId }));
    return [
      { icon: "arrow-up", label: t("library.moveUp"), disabled: at <= 0, run: () => step(item, -1) },
      { icon: "arrow-down", label: t("library.moveDown"), disabled: at === row.length - 1, run: () => step(item, 1) },
      { icon: "arrow-up", label: t("library.moveFirst"), disabled: at <= 0, run: place(row[0]?.id) },
      { icon: "arrow-down", label: t("library.moveLast"), disabled: at === row.length - 1, run: place(undefined) },
      ...(groups.length || groupId ? [null] : []),
      ...(groupId ? [{ icon: "take-out", label: t("group.takeOut"), run: () => takeOut([item.id], groupId) }] : []),
      ...groups.map((group) => ({ icon: "folder", label: t("library.moveInto").replace("{name}", () => pinLabel(group)), run: () => intoGroup([item.id], group.id) })),
      ...(item.kind === "group" ? [null, { icon: "take-out", label: t("group.ungroup"), run: () => { commit(ungroupPin(pins(), item.id)); if (openId === item.id) setOpenId(null); } }] : []),
      null,
      { icon: "trash", label: t("apps.remove"), danger: true, run: () => remove([item.id]) },
    ];
  };
  const listProps = {
    chosen, setChosen, missing, selecting: chosen.length > 0, menuFor, onOpen: open, onMove: move, onStep: step,
    onRemove: (item) => remove([item.id]),
  };
  const bar = chosen.length > 0 && <div className="command-bar dock-list-chosen" role="group" aria-label={t("library.selected").replace("{n}", () => String(chosen.length))}>
    <strong>{t("library.selected").replace("{n}", () => String(chosen.length))}</strong>
    {chosen.length > 1 && chosen.every((id) => canMergeKind(findPin(cfg.pinned, id)?.kind)) && <button type="button" className="button" onClick={() => makeGroup(chosen)}><Icon name="folder-plus" />{t("library.group")}</button>}
    {page?.kind === "group" && <button type="button" className="button" onClick={() => takeOut(chosen, page.id)}><Icon name="take-out" />{t("group.takeOut")}</button>}
    <button type="button" className="button" onClick={() => remove(chosen)}><Icon name="trash" />{t("apps.remove")}</button>
    <button type="button" className="button button-subtle" onClick={() => setChosen([])}>{t("trash.cancel")}</button>
  </div>;
  const undoButton = undo && undo.after === pinsKey(cfg.pinned) && <button type="button" className="button button-subtle" onClick={() => { set({ pinned: undo.before }); setUndo(null); }}><Icon name="undo" />{t("act.undo")}</button>;
  const problem = error && <InfoBar severity="error" onClose={() => setError("")} closeLabel={t("stack.close")}>{error}</InfoBar>;
  const dialogs = <>
    {adding != null && <AddAppsDialog cfg={cfg} set={set} into={adding} setInto={setAdding} onAdd={add} onClose={() => setAdding(null)} />}
    {picking && <IconPickerModal item={picking} onClose={() => setPicking(null)} onPick={(value) => { commit(updatePin(pins(), picking.id, { icon: value })); setPicking(null); }} />}
  </>;

  if (page) return <>
    <BreadcrumbHeader parent={t("overhaul.appsFolders")} title={pinLabel(page)} onBack={back} />
    {problem}
    {page.kind === "group" ? <>
      <GroupHead key={page.id} item={page} menu={menuFor(page, null)} naming={naming === page.id} onChange={change} onPickIcon={() => setPicking(page)} onAdd={() => setAdding(page.id)} />
      {bar || (undoButton && <div className="command-bar">{undoButton}</div>)}
      {page.children?.length ? <DockList {...listProps} rows={listRows(cfg.pinned, undefined, page.id)} root={page.id} label={pinLabel(page)} />
        : <p className="empty">{t("library.groupEmpty")}</p>}
      <div className="ui-group pin-hotkey"><PinHotkey pin={page} onChange={(hotkey) => change({ hotkey })} /></div>
    </> : <PinPage item={page} missing={missing.has(page.id)} menu={menuFor(page, cfg.pinned.find((item) => item.children?.some((child) => child.id === page.id))?.id)} onChange={change} onPickIcon={() => setPicking(page)} onError={setError} />}
    {dialogs}
  </>;

  const all = listRows(cfg.pinned, searching ? new Set(cfg.pinned.map((item) => item.id)) : unfolded);
  const rows = searching ? all.filter(({ item }) => item.kind !== "separator" && matchScore(pinLabel(item), query) > 0) : all;
  const found = searching ? shelve(shelf, cfg.pinned, query) : null;
  const more = found ? [...found.frequent, ...found.running, ...found.installed, ...found.utilities].filter((app) => !app.pinned).slice(0, 8) : [];
  const total = cfg.pinned.filter((item) => item.kind !== "separator").length;
  // Used often and nowhere on the dock: a click pins them.
  const missed = !searching && adding == null && shelf && cfg.usageRecommendationsEnabled !== false ? shelve(shelf, cfg.pinned, "", { ignored: cfg.ignoredAppSuggestions }).frequent.filter((app) => !app.pinned).slice(0, 4) : [];
  const has = (kind, action) => cfg.pinned.some((item) => [item, ...(item.children || [])].some((pin) => pin.kind === kind && (!action || pin.action === action)));
  return <>
    <PageHeader glyph="folder" title={t("overhaul.appsFolders")} meta={<button type="button" className="button button-accent" onClick={() => setAdding("")}><Icon name="plus" />{t("library.addApps")}</button>}>{t("library.pageHint")}</PageHeader>
    {problem}
    {!searching && cfg.pinned.length > 0 && <div className="look-preview apps-preview"><DockPreview cfg={cfg} stage large actual onSelect={open} /></div>}
    {bar || <header className="section-head" role="toolbar" aria-label={t("overhaul.appsFolders")}>
      <h2>{t("gallery.onDock")}<span className="count">{total}</span></h2>
      <label className="search-field"><Icon name="search" /><input type="search" aria-label={t("library.search")} placeholder={t("apps.search")} value={query} onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => { if (event.key === "Escape" && query) { event.preventDefault(); event.stopPropagation(); setQuery(""); } }} /></label>
      {undoButton}
      <Menu label={t("library.sort")} icon="sort" items={[
        { icon: "list", label: t("library.sortName"), run: () => sort("name") },
        { icon: "clock", label: t("library.sortUsed"), disabled: cfg.usageRecommendationsEnabled === false, run: () => sort("used") },
        { icon: "grid", label: t("library.sortKind"), run: () => sort("kind") },
      ]} />
      <Menu label={t("library.alsoAdd")} icon="plus" items={[
        { icon: "folder-plus", label: t("library.newGroup"), run: () => makeGroup([]) },
        { icon: "minus", label: t("m.separator"), run: () => commit([...pins(), newPin("separator")]) },
        { icon: "settings", label: t("next.addSettings"), disabled: has("action", "settings"), run: () => commit([...pins(), settingsPin()]) },
        { icon: "trash", label: t("apps.addTrash"), disabled: has("trash"), run: () => commit([...pins(), newPin("trash", t("trash.name"))]) },
      ]} />
    </header>}
    {cfg.pinned.length === 0 && !searching ? <div className="empty dock-list-empty"><p>{t("overhaul.empty")}</p></div>
      : rows.length > 0 && <DockList {...listProps} rows={rows} still={searching} label={t("apps.inDock")} openIds={unfolded}
        setOpen={searching ? undefined : (id, on) => setUnfolded((ids) => { const next = new Set(ids); if (on) next.add(id); else next.delete(id); return next; })} />}
    {!searching && cfg.pinned.length > 1 && <p className="dock-list-hint">{t("library.orderHint")}</p>}
    {missed.length > 0 && <section className="dock-list-more"><header className="section-head"><h2>{t("library.missed")}</h2></header><ul className="app-cards">{missed.map((app) => <AppCard key={app.key} app={app} onAdd={(pin) => commit([...pins(), pin])} />)}</ul></section>}
    {more.length > 0 && <section className="dock-list-more"><header className="section-head"><h2>{t("library.title")}</h2></header><ul className="app-cards">{more.map((app) => <AppCard key={app.key} app={app} onAdd={(pin) => commit([...pins(), pin])} />)}</ul></section>}
    {searching && !rows.length && !more.length && <p className="empty" role="status">{t("add.none")}</p>}
    {dialogs}
  </>;
}
