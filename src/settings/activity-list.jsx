/* What Booki did by itself, with a way back where there is one. */
import React from "react";
import { invoke } from "../api.js";
import { sentence } from "../activity.js";
import { putBack } from "../pins.js";
import { curLang, t } from "../i18n.js";
import { AppIcon } from "./app-icon.jsx";
import { Icon } from "./ui.jsx";

const DAY = 86400000;
/** "14:05" today, "yesterday", then the date. */
function when(at, now = Date.now()) {
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  if (at >= midnight) return new Date(at).toLocaleTimeString(curLang(), { hour: "numeric", minute: "2-digit" });
  if (at >= midnight - DAY) return new Intl.RelativeTimeFormat(curLang(), { numeric: "auto" }).format(-1, "day");
  return new Date(at).toLocaleDateString(curLang(), { day: "numeric", month: "short" });
}

export function ActivityList({ cfg, set, entries }) {
  const undo = async (entry) => {
    await set({ pinned: putBack(cfg.pinned, entry.pins) }, { flush: true });
    await invoke("activity_undone", { id: entry.id }).catch(() => {});
  };
  return <ul className="activity-list">{entries.map((entry) => {
    const { glyph, title, detail } = sentence(entry);
    const app = entry.pins?.length === 1 ? entry.pins[0].pin : null;
    return <li key={entry.id}>
      {app ? <AppIcon path={app.path} name={app.name} /> : <Icon name={glyph} className="activity-icon" />}
      <span className="activity-text"><strong>{title}</strong>{detail && <span>{detail}</span>}</span>
      <time dateTime={new Date(entry.at).toISOString()}>{when(entry.at)}</time>
      {entry.undone ? <span className="activity-undone"><Icon name="check" />{t("activity.undone")}</span>
        : entry.pins?.length > 0 && <button type="button" className="button" onClick={() => undo(entry)}><Icon name="undo" />{t("activity.putBack")}</button>}
    </li>;
  })}</ul>;
}
