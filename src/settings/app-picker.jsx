/* A short list of chosen apps, as chips, and a search to add more. A PC knows
   dozens of apps: only the chosen ones stay in view. */
import React, { useRef, useState } from "react";
import { t } from "../i18n.js";
import { matchScore } from "../dock/app-candidates.js";
import { AppIcon } from "./app-library.jsx";
import { Icon } from "./ui.jsx";

const Face = ({ app }) => <AppIcon path={app.path || ""} name={app.name} />;

/** `chosen` and `options` are `[{ id, name, path }]`; `path` only draws the icon. */
export function AppPicker({ label, chosen, options, suggested = [], empty, onAdd, onRemove }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const opener = useRef(null);
  const taken = new Set(chosen.map((app) => app.id));
  const free = options.filter((app) => !taken.has(app.id));
  const found = free.map((app) => ({ app, score: matchScore(app.name, query) })).filter(({ score }) => score)
    .sort((a, b) => b.score - a.score || a.app.name.localeCompare(b.app.name)).map(({ app }) => app);
  const offer = suggested.filter((app) => !taken.has(app.id));
  const close = () => { setOpen(false); setQuery(""); opener.current?.focus(); };
  return <div className="app-picker">
    <div className="app-chips">
      {chosen.map((app) => <span className="app-chip" key={app.id}>
        <Face app={app} /><span className="app-chip-name">{app.name}</span>
        <button type="button" aria-label={`${t("beh.removeApp")} ${app.name}`} title={t("beh.removeApp")} onClick={() => onRemove(app)}><Icon name="x" /></button>
      </span>)}
      {!chosen.length && <span className="ui-row-hint">{empty}</span>}
      <button ref={opener} type="button" className="button app-picker-open" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}><Icon name="plus" />{t("picker.add")}</button>
      {offer.length > 0 && <button type="button" className="button button-subtle" onClick={() => onAdd(offer)}>{t("picker.fromDock").replace("{n}", () => String(offer.length))}</button>}
    </div>
    {open && <div className="app-picker-list" role="group" aria-label={label} onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); close(); } }}>
      <label className="search-field"><Icon name="search" /><input autoFocus type="search" aria-label={t("picker.search")} placeholder={t("picker.search")} value={query} onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => { if (event.key === "Enter" && found.length) { event.preventDefault(); onAdd([found[0]]); setQuery(""); } }} /></label>
      <div className="app-picker-rows">
        {found.map((app) => <button type="button" key={app.id} onClick={() => onAdd([app])}><Face app={app} /><span>{app.name}</span><Icon name="plus" /></button>)}
        {!found.length && <p className="muted" role="status">{t(free.length ? "add.none" : "picker.none")}</p>}
      </div>
    </div>}
  </div>;
}
