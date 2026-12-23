/* "What's new", as a dialog inside Settings. */
import React, { useState } from "react";
import { createPortal } from "react-dom";
import { dock } from "../api.js";
import { t } from "../i18n.js";
import { currentRelease, formatReleaseDate, previousReleases } from "../release-notes.js";
import { Icon, useModalControls } from "./ui.jsx";
import { isotype } from "../brand-mark.js";

const OLDER = "https://github.com/punkable/booki/tree/main/docs/releases";
const ICONS = { settings: "settings", sparkles: "sparkles", search: "search", undo: "take-out", performance: "zap" };

function SectionIcon({ name }) {
  return <Icon name={ICONS[name] || "info"} className="release-icon" />;
}

function Release({ entry }) {
  return entry.sections.map((section, index) => <section key={index} className="release-section">
    <h3><SectionIcon name={section.icon} />{section.title}</h3>
    <ul>{section.notes.map((note, i) => <li key={i}>{note}</li>)}</ul>
  </section>);
}

function History({ older }) {
  const [open, setOpen] = useState(false);
  return <details className="release-history" onToggle={(event) => setOpen(event.currentTarget.open)}>
    <summary>{t("overhaul.history")}</summary>
    {open && older.map((entry) => <HistoricalRelease key={entry.version} entry={entry} />)}
    {open && <p><button type="button" className="link" onClick={() => dock.launch(OLDER)}>{t("cl.older")}<Icon name="external" /></button></p>}
  </details>;
}

function HistoricalRelease({ entry }) {
  const [open, setOpen] = useState(false);
  return <details className="release-history-entry" onToggle={(event) => setOpen(event.currentTarget.open)}>
    <summary><strong>v{entry.version}</strong><span>{formatReleaseDate(entry.date)}</span><span>{entry.headline}</span></summary>
    {open && <Release entry={entry} />}
  </details>;
}

export function ChangelogModal({ onClose }) {
  useModalControls(onClose);
  const latest = currentRelease();
  return createPortal(<div className="modal-scrim" onClick={onClose}>
    <div className="modal release-modal" role="dialog" aria-modal="true" aria-label={t("cl.title")} onClick={(e) => e.stopPropagation()}>
      <header className="modal-head">
        <h2><img src={isotype} alt="" />{t("cl.title")}</h2>
        <button type="button" className="icon-button" aria-label={t("stack.close")} onClick={onClose}><Icon name="x" /></button>
      </header>
      <div className="modal-body">
        <p className="release-meta"><span className="badge">v{latest.version}</span><span>{formatReleaseDate(latest.date)}</span></p>
        {latest.headline && <p className="release-headline">{latest.headline}</p>}
        <Release entry={latest} />
        <History older={previousReleases()} />
      </div>
      <footer className="modal-foot"><button type="button" className="button button-accent" onClick={onClose}>{t("cl.ok")}</button></footer>
    </div>
  </div>, document.body);
}
