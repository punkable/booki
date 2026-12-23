/* A few ideas for the dock, from how it is used on this PC: an app used a lot
   that is not on it, one nobody opens, apps always opened together. Each is a
   button away, can be undone, and once dismissed is not offered again. */
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { groupPins, pinsKey } from "../pins.js";
import { appCategory, pathKey, pinnedKeys } from "../dock/app-candidates.js";
import { AppIcon } from "./app-library.jsx";
import { Icon } from "./ui.jsx";

const SHOWN = 3;
const listed = (names) => names.join(", ");

/** What to offer now: at most three, the most useful first. */
export function ideasFor(cfg, found) {
  const ignored = new Set(cfg.ignoredAppSuggestions || []);
  const pin = (id) => cfg.pinned.find((item) => item.id === id && item.kind === "app");
  const keys = pinnedKeys(cfg.pinned);
  const ideas = [];
  const group = (found.group || []).map(pin).filter(Boolean);
  if (group.length > 1) ideas.push({ kind: "group", key: `group:${group.map((item) => item.id).sort().join(",")}`, pins: group });
  const unused = (found.unused || []).map(([id, days]) => ({ item: pin(id), days })).filter(({ item }) => item && !ignored.has(`unused:${item.id}`));
  for (const app of (found.add || []).filter((app) => appCategory(app) !== "utilities" && !keys.has(pathKey(app.path))).slice(0, 2)) ideas.push({ kind: "add", key: pathKey(app.path), app });
  if (unused.length) ideas.push({ kind: "unused", key: "", pins: unused.slice(0, 4).map(({ item }) => item), days: Math.min(...unused.slice(0, 4).map(({ days }) => days)) });
  return ideas.filter((idea) => !ignored.has(idea.key)).slice(0, SHOWN);
}

export function DockIdeas({ cfg, set }) {
  const [found, setFound] = useState(null);
  const [done, setDone] = useState(null); // { text, before, after }
  useEffect(() => {
    let alive = true;
    if (cfg.usageRecommendationsEnabled !== false) dockApi.dockIdeas().then((ideas) => { if (alive) setFound(ideas || null); }).catch(() => {});
    return () => { alive = false; };
  }, [cfg.usageRecommendationsEnabled]);
  const ideas = found && cfg.usageRecommendationsEnabled !== false ? ideasFor(cfg, found) : [];
  const undoable = done && pinsKey(cfg.pinned) === done.after;
  if (!ideas.length && !undoable) return null;

  const apply = (pinned, text) => { setDone({ text, before: cfg.pinned, after: pinsKey(pinned) }); set({ pinned }); };
  const dismiss = (idea) => {
    const keys = idea.kind === "unused" ? idea.pins.map((item) => `unused:${item.id}`) : [idea.key];
    set({ ignoredAppSuggestions: [...new Set([...(cfg.ignoredAppSuggestions || []), ...keys])].slice(-256) });
  };
  const look = {
    add: ({ app }) => ({ apps: [app], title: t("ideas.add").replace("{name}", () => app.name), action: t("ideas.addDo"),
      run: () => apply([...cfg.pinned, { id: crypto.randomUUID(), kind: "app", name: app.name, path: app.path, args: [] }], t("ideas.added").replace("{name}", () => app.name)) }),
    unused: ({ pins, days }) => ({ apps: pins, title: t("ideas.unused").replace("{names}", () => listed(pins.map((item) => item.name))).replace("{n}", () => String(Math.floor(days / 7))), action: t("ideas.unusedDo"),
      run: () => apply(cfg.pinned.filter((item) => !pins.includes(item)), t("ideas.removed").replace("{names}", () => listed(pins.map((item) => item.name)))) }),
    group: ({ pins }) => ({ apps: pins, title: t("ideas.group").replace("{names}", () => listed(pins.map((item) => item.name))), action: t("ideas.groupDo"),
      run: () => apply(groupPins(cfg.pinned, pins.map((item) => item.id), { id: crypto.randomUUID(), kind: "group", name: t("group.new"), path: "", args: [] }), t("ideas.grouped")) }),
  };
  return <section className="card setup-card home-ideas" aria-labelledby="ideas-title">
    <header className="setup-head"><h2 id="ideas-title">{t("ideas.title")}</h2></header>
    <ul className="setup-steps">
      {undoable && <li role="status"><Icon name="check" className="setup-icon" /><span className="setup-text"><strong>{done.text}</strong></span>
        <span className="setup-actions"><button type="button" className="button" onClick={() => { set({ pinned: done.before }); setDone(null); }}><Icon name="undo" />{t("act.undo")}</button></span></li>}
      {ideas.map((idea) => { const { apps, title, action, run } = look[idea.kind](idea); return <li key={idea.kind + idea.key}>
        <span className="idea-apps">{apps.slice(0, 3).map((app) => <AppIcon key={app.path} path={app.path} name={app.name} />)}</span>
        <span className="setup-text"><strong>{title}</strong></span>
        <span className="setup-actions">
          <button type="button" className="button" onClick={run}>{action}</button>
          <button type="button" className="icon-button button-subtle" aria-label={`${t("ideas.dismiss")}: ${title}`} title={t("ideas.dismiss")} onClick={() => dismiss(idea)}><Icon name="x" /></button>
        </span>
      </li>; })}
    </ul>
  </section>;
}
