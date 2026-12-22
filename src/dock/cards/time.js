/* Clock, calendar, focus and weather: what changes with the time. */
import { dock as dockApi } from "../../api.js";
import { curLang, t } from "../../i18n.js";
import { icon } from "../../icons.js";
import { dndActive, onFocusDndChange } from "../focus-dnd.js";
import { findWidgetPin } from "../helpers.js";
import { formatTimer, tasksSummary, timerSeconds } from "../productivity.js";
import { taskDone } from "../remind-model.js";
import { S } from "../state.js";
import { setTileLabel } from "../tooltip.js";
import { formatDegrees } from "../weather-codes.js";
import { clockParts, setText } from "../widget-view.js";
import { eachWidget } from "./registry.js";

// The poll loop ticks every second so the clock rolls over promptly, but the
// card only shows hours and minutes: 59 of every 60 ticks used to reformat the
// same two strings with Intl and write them straight back into the DOM. Keep
// the 1s cadence (it is what makes the rollover feel immediate) and skip the
// work when the displayed minute has not changed.
export function tickClocks() {
  if (S.hiddenState) return; // don't update a tucked-away dock
  const now = new Date();
  tickProductivity();
  eachWidget("clock", (el) => {
    const style = findWidgetPin(el.dataset.id)?.style || {};
    const { key, time, date } = clockParts(now, curLang(), style);
    if (el.dataset.clockKey === key) return;
    el.dataset.clockKey = key;
    el.classList.toggle("clock-no-date", style.showDate === false);
    setText(el, date, time);
  });
}

const weatherCache = new Map();
// A small moon on the Focus card while Windows holds notifications.
function paintDndBadge(el, on) {
  let badge = el.querySelector(".focus-dnd-badge");
  if (on && !badge) {
    badge = document.createElement("span"); badge.className = "focus-dnd-badge";
    badge.innerHTML = icon("moon"); badge.setAttribute("role", "img");
    badge.setAttribute("aria-label", t("focus.dndOn")); badge.title = t("focus.dndOn");
    el.appendChild(badge);
  } else if (!on && badge) badge.remove();
  el.classList.toggle("focus-dnd", on);
}
onFocusDndChange(() => eachWidget("focus", (el) => paintDndBadge(el, dndActive())));
export function tickProductivity() {
  // Focus shows the running (or just finished) timer, otherwise the next task.
  eachWidget("focus", (el) => {
    const item = findWidgetPin(el.dataset.id); if (!item) return;
    const style = item.style || {};
    const seconds = timerSeconds(style);
    const finished = !!style.endsAt && seconds === 0;
    const summary = tasksSummary(style.tasks, taskDone);
    // With a time of its own, the time goes first.
    const next = (style.tasks || []).find((task) => !taskDone(task));
    if (next?.remind) summary.next = `${next.remind.at} · ${next.text}`;
    if (style.endsAt) setText(el, finished ? t("focus.finished") : summary.next || t("w.focus"), formatTimer(seconds));
    else if (summary.total) setText(el, summary.next || t("focus.allDone"), `${summary.done}/${summary.total}`);
    else setText(el, t("w.focus"), formatTimer(seconds));
    el.classList.toggle("focus-finished", finished);
    paintDndBadge(el, dndActive());
  });
  eachWidget("calendar", (el) => setText(el, new Date().toLocaleDateString(curLang(), { month: "short", weekday: "short" }), String(new Date().getDate())));
  eachWidget("weather", (el) => {
    const style = findWidgetPin(el.dataset.id)?.style || {};
    if (!Number.isFinite(style.latitude) || !Number.isFinite(style.longitude)) { setText(el, t("focus.noCity"), "—"); return; }
    const key = `${style.latitude},${style.longitude}`;
    let cached = weatherCache.get(key);
    if (!cached || (!cached.pending && Date.now() >= cached.expires)) {
      cached = { pending: true, expires: Date.now() + 600000, value: cached?.value }; weatherCache.set(key, cached);
      const record = cached;
      dockApi.weatherCurrent(style.latitude, style.longitude).then((value) => {
        record.value = value; record.error = false;
      }, () => { record.error = true; record.expires = Date.now() + 60000; }).finally(() => { record.pending = false; if (!S.hiddenState) tickProductivity(); });
    }
    const value = cached.value;
    // Today's range sits beside the city when Open-Meteo returned it.
    const range = value && Number.isFinite(value.temperature_max) && Number.isFinite(value.temperature_min) ? ` · ${formatDegrees(value.temperature_max, style.units)}/${formatDegrees(value.temperature_min, style.units)}` : "";
    setText(el, `${style.city || t("w.weather")}${range}`, value ? formatDegrees(value.temperature_2m, style.units) : cached.error ? t("focus.weatherError") : "…");
    setTileLabel(el, `${style.city || t("w.weather")} · Open-Meteo`);
  });
}
