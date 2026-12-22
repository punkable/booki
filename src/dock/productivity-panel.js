import { t, curLang } from "../i18n.js";
import { calendarMonth, calendarWeekStart, toggleTimer, timerSeconds, formatTimer, tasksSummary } from "./productivity.js";
import { dock as dockApi } from "../api.js";
import { icon } from "../icons.js";
import { WIDGET_GLYPHS } from "../widgets-meta.js";
import { weatherKind, formatDegrees, formatHour, formatWeekday } from "./weather-codes.js";
import { clockParts } from "./widget-view.js";
import { makeReminder, markDone, parseTime, reminderLabel, ringsOn, splitTime, taskDone, upcoming, weekdays } from "./remind-model.js";

// One forecast per city for ten minutes, however often the panel is reopened.
const forecastCache = new Map();
function loadForecast(request, latitude, longitude) {
  const key = `${latitude},${longitude}`;
  const hit = forecastCache.get(key);
  if (hit && Date.now() < hit.expires) return hit.promise;
  const entry = { promise: Promise.resolve().then(() => request(latitude, longitude)), expires: Date.now() + 600000 };
  forecastCache.set(key, entry);
  entry.promise.catch(() => { if (forecastCache.get(key) === entry) forecastCache.delete(key); });
  return entry.promise;
}

/* Build with textContent: task text and remote city names never become HTML. */
export function buildProductivityPanel(item, { save, weatherSearch, weatherForecast = dockApi.weatherForecast, pins = () => [], close }) {
  const panel = document.createElement("div");
  panel.className = "productivity-panel";
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-label", t(`w.${item.widget}`));
  const head = document.createElement("div"); head.className = "productivity-head";
  // Same title row as the system panels: the widget's glyph, then its name.
  const title = document.createElement("div"); title.className = "widget-panel-title";
  const titleGlyph = document.createElement("span"); titleGlyph.className = "widget-panel-icon"; titleGlyph.innerHTML = icon(WIDGET_GLYPHS[item.widget] || "sparkles");
  const name = document.createElement("strong"); name.textContent = t(`w.${item.widget}`); title.append(titleGlyph, name); head.appendChild(title);
  const button = (label, fn, container = panel) => {
    const b = document.createElement("button"); b.type = "button"; b.textContent = label;
    b.className = "productivity-button"; b.addEventListener("click", fn); container.appendChild(b); return b;
  };
  const closeButton = document.createElement("button"); closeButton.type = "button"; closeButton.className = "stack-close";
  closeButton.innerHTML = icon("x"); closeButton.title = t("stack.close"); closeButton.setAttribute("aria-label", t("stack.close"));
  closeButton.addEventListener("click", close); head.appendChild(closeButton); panel.appendChild(head);
  const body = document.createElement("div"); panel.appendChild(body);
  let timer = null;
  let monthOffset = 0;
  let queue = Promise.resolve();
  let disposed = false;
  let remindingId = null; // the task whose reminder is being set
  panel.dispose = () => { disposed = true; clearInterval(timer); };
  const update = (patch) => {
    queue = queue.then(async () => {
      const old = item.style;
      item.style = { ...(old || {}), ...(typeof patch === "function" ? patch(old || {}) : patch) };
      body.querySelector(".productivity-save-error")?.remove();
      try { await save(item, old); if (!disposed) draw(); }
      catch (failure) {
        item.style = old;
        if (disposed) return;
        const error = document.createElement("div"); error.className = "productivity-save-error"; error.setAttribute("role", "alert");
        const unavailable = failure?.code === "WIDGET_UNAVAILABLE";
        const message = document.createElement("p"); message.textContent = t(unavailable ? "focus.widgetUnavailable" : "overhaul.failed"); error.append(message);
        if (!unavailable) button(t("focus.retry"), () => update(patch), error);
        body.appendChild(error);
      }
    });
    return queue;
  };
  const SECTIONS = { timer: ["timer"], tasks: ["tasks"], focus: ["timer", "tasks"], calendar: ["calendar"], clock: ["clock", "calendar"], weather: ["weather"] };
  function draw() {
    if (disposed) return;
    clearInterval(timer);
    // Every save repaints this panel: a task being typed and the control in
    // use must outlive it.
    const typing = body.querySelector(".focus-new-task");
    const draft = typing && !typing.dataset.sent ? typing.value : "";
    const controls = () => [...body.querySelectorAll("button, input, select, textarea")];
    const at = controls().indexOf(document.activeElement);
    body.replaceChildren();
    const st = item.style || {};
    for (const name of SECTIONS[item.widget] || []) {
      const section = document.createElement("section"); section.className = `productivity-section productivity-${name}`;
      body.appendChild(section);
      DRAW[name](section, st);
    }
    const next = body.querySelector(".focus-new-task");
    if (next && draft) next.value = draft;
    if (at >= 0) controls()[at]?.focus({ preventScroll: true });
  }
  const iconButton = (glyph, label, className, run) => {
    const el = document.createElement("button"); el.type = "button"; el.className = `stack-close ${className}`;
    el.innerHTML = icon(glyph); el.title = label; el.setAttribute("aria-label", label);
    el.addEventListener("click", run);
    return el;
  };
  function taskRow(task, change) {
    const row = document.createElement("li"); row.className = "focus-task";
    const label = document.createElement("label");
    const box = document.createElement("input"); box.type = "checkbox"; box.checked = taskDone(task); box.setAttribute("aria-label", task.text);
    box.addEventListener("change", () => { const done = box.checked; change(task.id, (entry) => markDone(entry, done)); });
    const words = document.createElement("span"); words.className = "task-words";
    const edit = document.createElement("button"); edit.type = "button"; edit.className = "task-edit"; edit.textContent = task.text;
    edit.setAttribute("aria-label", `${t("apps.rename")}: ${task.text}`);
    edit.addEventListener("click", (event) => { event.preventDefault(); rename(task, edit, change); });
    words.append(edit);
    const remindMe = () => { remindingId = remindingId === task.id ? null : task.id; draw(); body.querySelector(".task-remind-time")?.focus(); };
    if (task.remind) {
      const when = document.createElement("button"); when.type = "button"; when.className = "task-when";
      when.innerHTML = icon("bell"); when.append(reminderLabel(task.remind));
      when.addEventListener("click", (event) => { event.preventDefault(); remindMe(); });
      words.append(when);
    }
    label.append(box, words);
    row.append(label);
    if (!task.remind) row.append(iconButton("bell", `${t("remind.add")}: ${task.text}`, "focus-task-remove", remindMe));
    row.append(iconButton("x", `${t("apps.remove")}: ${task.text}`, "focus-task-remove", () => update((current) => ({ tasks: (current.tasks || []).filter((entry) => entry.id !== task.id) }))));
    return row;
  }
  function rename(task, edit, change) {
    const input = document.createElement("input"); input.className = "task-rename"; input.value = task.text; input.maxLength = 200; input.setAttribute("aria-label", t("apps.rename"));
    edit.replaceWith(input); input.focus();
    let done = false;
    const commit = () => {
      if (done) return;
      done = true;
      const value = input.value.trim();
      if (value) change(task.id, (entry) => ({ ...entry, text: value })); else draw();
    };
    input.addEventListener("blur", commit);
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") commit();
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); done = true; draw(); }
    });
  }
  // Like a phone's alarm: a time, and the days it repeats on. No day: once.
  function reminderEditor(task, change) {
    const row = document.createElement("li"); row.className = "task-remind";
    const next = new Date(); next.setHours(next.getHours() + 1, 0, 0, 0);
    const days = new Set(task.remind?.days || []);
    const time = document.createElement("input"); time.className = "task-remind-time"; time.inputMode = "numeric"; time.maxLength = 5;
    time.value = task.remind?.at || `${String(next.getHours()).padStart(2, "0")}:00`; time.setAttribute("aria-label", t("remind.time"));
    const chips = document.createElement("div"); chips.className = "task-remind-days"; chips.setAttribute("role", "group"); chips.setAttribute("aria-label", t("remind.repeat"));
    const when = document.createElement("small");
    const say = () => {
      const at = parseTime(time.value);
      time.toggleAttribute("aria-invalid", !at);
      when.textContent = at ? reminderLabel(makeReminder(at, [...days])) : t("remind.badTime");
    };
    for (const { day, short, name } of weekdays(calendarWeekStart(navigator.language || curLang()))) {
      const chip = document.createElement("button"); chip.type = "button"; chip.textContent = short; chip.title = name; chip.setAttribute("aria-label", name);
      chip.setAttribute("aria-pressed", String(days.has(day)));
      chip.addEventListener("click", () => { if (!days.delete(day)) days.add(day); chip.setAttribute("aria-pressed", String(days.has(day))); say(); });
      chips.append(chip);
    }
    const close = () => { remindingId = null; };
    const save = () => {
      const at = parseTime(time.value);
      if (!at) { time.focus(); return; }
      close();
      change(task.id, (entry) => ({ ...entry, done: false, doneOn: "", remind: makeReminder(at, [...days]) }));
    };
    time.addEventListener("input", say);
    time.addEventListener("focus", () => time.select());
    row.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && e.target === time) { e.preventDefault(); save(); }
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); draw(); }
    });
    const foot = document.createElement("div"); foot.className = "task-remind-foot"; foot.append(when);
    if (task.remind) button(t("apps.remove"), () => { close(); change(task.id, ({ remind: _gone, ...entry }) => entry); }, foot);
    button(t("remind.save"), save, foot).classList.add("is-primary");
    const top = document.createElement("div"); top.className = "task-remind-top"; top.append(time, chips);
    row.append(top, foot);
    say();
    return row;
  }
  const DRAW = {
    clock(body, st) {
      const time = document.createElement("time"); const date = document.createElement("p");
      body.append(time, date);
      const paint = () => {
        const now = new Date(); const value = clockParts(now, curLang(), st);
        if (time.textContent !== value.time) { time.textContent = value.time; time.dateTime = now.toISOString(); }
        if (date.textContent !== value.date) date.textContent = value.date;
      };
      paint(); timer = setInterval(() => { if (disposed) clearInterval(timer); else paint(); }, 1000);
    },
    timer(body, st) {
      // Countdown inside a ring that empties as the block runs.
      const total = Math.min(180, Math.max(1, Number(st.minutes) || 25)) * 60;
      const running = !!st.endsAt && timerSeconds(st) > 0;
      const dial = document.createElement("div"); dial.className = "focus-dial"; dial.classList.toggle("is-running", running);
      const ring = 2 * Math.PI * 52;
      dial.innerHTML = `<svg viewBox="0 0 120 120" aria-hidden="true"><circle class="focus-dial-track" cx="60" cy="60" r="52"/><circle class="focus-dial-progress" cx="60" cy="60" r="52" stroke-dasharray="${ring.toFixed(2)}"/></svg>`;
      const progress = dial.querySelector(".focus-dial-progress");
      const value = document.createElement("div"); value.className = "focus-countdown"; value.setAttribute("role", "timer");
      dial.appendChild(value); body.appendChild(dial);
      const paint = () => {
        const left = timerSeconds(st);
        value.textContent = formatTimer(left);
        progress.style.strokeDashoffset = String((ring * (1 - Math.min(1, left / total))).toFixed(2));
      };
      paint();
      if (running) timer = setInterval(() => { if (!panel.isConnected) { clearInterval(timer); return; } paint(); if (timerSeconds(st) === 0) { clearInterval(timer); // Typing a task: finish the redraw when the field is left, not mid-word.
if (panel.querySelector("input:focus")) panel.addEventListener("focusout", () => draw(), { once: true }); else draw(); } }, 1000);
      const row = document.createElement("div"); row.className = "focus-actions focus-timer-actions"; body.appendChild(row);
      const toggle = document.createElement("button"); toggle.type = "button"; toggle.className = "focus-primary";
      toggle.innerHTML = icon(running ? "pause" : "play"); toggle.append(text("span", "", t(running ? "focus.pause" : "focus.start")));
      toggle.addEventListener("click", () => update((current) => toggleTimer(current))); row.appendChild(toggle);
      const reset = document.createElement("button"); reset.type = "button"; reset.className = "stack-close focus-icon-button";
      reset.innerHTML = icon("refresh"); reset.title = t("focus.reset"); reset.setAttribute("aria-label", t("focus.reset"));
      reset.addEventListener("click", () => update({ endsAt: null, remaining: null })); row.appendChild(reset);
      // Duration as a stepper; the field stays editable for any value from 1 to 180.
      const minutes = Math.min(180, Math.max(1, Number(st.minutes) || 25));
      const setMinutes = (next) => update({ minutes: Math.max(1, Math.min(180, Math.round(next) || 25)), endsAt: null, remaining: null });
      const stepper = document.createElement("div"); stepper.className = "focus-stepper";
      const label = text("span", "focus-stepper-label", t("focus.duration"));
      const less = document.createElement("button"); less.type = "button"; less.innerHTML = icon("minus"); less.setAttribute("aria-label", `${t("focus.duration")} −5`); less.disabled = minutes <= 1;
      less.addEventListener("click", () => setMinutes(minutes <= 5 ? 1 : Math.ceil(minutes / 5) * 5 - 5));
      const input = document.createElement("input"); input.type = "number"; input.min = "1"; input.max = "180"; input.value = String(minutes); input.setAttribute("aria-label", t("focus.duration"));
      input.addEventListener("change", () => setMinutes(Number(input.value)));
      const more = document.createElement("button"); more.type = "button"; more.innerHTML = icon("plus"); more.setAttribute("aria-label", `${t("focus.duration")} +5`); more.disabled = minutes >= 180;
      more.addEventListener("click", () => setMinutes(minutes < 5 ? 5 : Math.floor(minutes / 5) * 5 + 5));
      const controls = document.createElement("div"); controls.className = "focus-stepper-controls"; controls.append(less, input, more);
      stepper.append(label, controls); body.appendChild(stepper);
      if (item.widget !== "focus") return;
      // Quiet-time options sit beside Start as two toggle icons (Do not disturb,
      // keep the dock tucked away), named on hover; on reads as the accent fill.
      for (const [key, glyph, label, on] of [["dnd", "moon", "focus.dnd", st.dnd === true], ["tuckDuringFocus", "eye-off", "focus.tuck", !!st.tuckDuringFocus]]) {
        const option = document.createElement("button"); option.type = "button";
        option.className = `stack-close focus-icon-button focus-option-${key}`; option.setAttribute("role", "switch");
        option.setAttribute("aria-checked", String(on)); option.title = t(label); option.setAttribute("aria-label", t(label));
        option.innerHTML = icon(glyph);
        option.addEventListener("click", () => update({ [key]: !on }));
        row.appendChild(option);
      }
    },
    tasks(body, st) {
      const list = Array.isArray(st.tasks) ? st.tasks : [];
      const summary = tasksSummary(list, taskDone);
      const heading = document.createElement("div"); heading.className = "focus-tasks-head";
      heading.append(text("strong", "", t("w.tasks")));
      if (summary.total) heading.append(text("span", "", `${summary.done}/${summary.total}`));
      body.appendChild(heading);
      const items = document.createElement("ul"); items.className = "focus-task-list"; body.appendChild(items);
      const change = (id, fn) => update((current) => ({ tasks: (current.tasks || []).map((entry) => (entry.id === id ? fn(entry) : entry)) }));
      for (const task of list) items.append(taskRow(task, change), ...(remindingId === task.id ? [reminderEditor(task, change)] : []));
      const form = document.createElement("form"); form.className = "focus-add-task";
      const input = document.createElement("input"); input.className = "focus-new-task"; input.placeholder = t("focus.newTask"); input.title = t("remind.hint"); input.setAttribute("aria-label", t("focus.newTask")); input.maxLength = 200; input.autocomplete = "off";
      const add = document.createElement("button"); add.type = "submit"; add.className = "weather-search-go"; add.innerHTML = icon("plus"); add.title = t("focus.newTask"); add.setAttribute("aria-label", t("focus.newTask"));
      form.append(input, add);
      form.addEventListener("submit", (event) => {
        event.preventDefault(); const value = input.value.trim();
        if (!value || input.disabled || list.length >= 100) return;
        input.disabled = true; add.disabled = true; input.dataset.sent = "true";
        update((current) => ({ tasks: [...(current.tasks || []), { id: crypto.randomUUID(), done: false, ...splitTime(value) }] })).finally(() => {
          input.disabled = false; add.disabled = false;
          if (panel.isConnected) panel.querySelector(".focus-new-task")?.focus();
        });
      }); body.appendChild(form);
    },
    calendar(body, st) {
      const now = new Date();
      const date = new Date(now.getFullYear(), now.getMonth() + monthOffset, 1);
      const soon = upcoming(pins(), now);
      if (soon.length) {
        const list = document.createElement("ul"); list.className = "agenda"; list.setAttribute("aria-label", t("remind.upcoming"));
        for (const { text: what, remind, when } of soon.slice(0, 3)) {
          const row = document.createElement("li");
          const day = when.toDateString() === now.toDateString() ? t("focus.today") : when.toLocaleDateString(curLang(), { weekday: "short", day: "numeric" });
          row.append(text("span", "agenda-when", `${day} ${remind.at}`), text("span", "agenda-what", what));
          list.append(row);
        }
        body.appendChild(list);
      }
      const nav = document.createElement("div"); nav.className = "focus-month"; body.appendChild(nav);
      const label = text("strong", "focus-month-title", ((s) => s.charAt(0).toLocaleUpperCase(curLang()) + s.slice(1))(date.toLocaleDateString(curLang(), { month: "long", year: "numeric" }))); label.setAttribute("aria-live", "polite"); nav.appendChild(label);
      if (monthOffset !== 0) { const today = document.createElement("button"); today.type = "button"; today.className = "focus-today"; today.textContent = t("focus.today"); today.addEventListener("click", () => { monthOffset = 0; draw(); }); nav.appendChild(today); }
      for (const [name, step, key] of [["chevron-left", -1, "premium.previousMonth"], ["chevron-right", 1, "premium.nextMonth"]]) {
        const go = document.createElement("button"); go.type = "button"; go.className = "stack-close"; go.innerHTML = icon(name); go.title = t(key); go.setAttribute("aria-label", t(key));
        go.addEventListener("click", () => { monthOffset += step; draw(); }); nav.appendChild(go);
      }
      const grid = document.createElement("div"); grid.className = "focus-calendar";
      const weekStart = [0, 1].includes(st.weekStart) ? st.weekStart : calendarWeekStart(navigator.language || curLang());
      for (let i = 0; i < 7; i++) { const cell = document.createElement("strong"); cell.textContent = new Date(2024, 0, 7 + weekStart + i).toLocaleDateString(curLang(), { weekday: "narrow" }); grid.appendChild(cell); }
      for (const day of calendarMonth(date, weekStart)) {
        const cell = document.createElement("span"); cell.textContent = day ? String(day) : "";
        const isToday = monthOffset === 0 && day === now.getDate();
        if (isToday) { cell.className = "today"; cell.setAttribute("aria-label", `${t("focus.today")}, ${day}`); cell.setAttribute("aria-current", "date"); }
        // A dot under the days that hold a reminder.
        const whole = day && new Date(date.getFullYear(), date.getMonth(), day);
        const that = whole && (monthOffset > 0 || (monthOffset === 0 && day >= now.getDate())) ? soon.filter(({ remind }) => ringsOn(remind, whole)) : [];
        if (that.length) { cell.classList.add("has-reminder"); cell.title = that.map(({ text: what, remind }) => `${remind.at} ${what}`).join("\n"); }
        grid.appendChild(cell);
      }
      body.appendChild(grid);
    },
    weather(body, st) {
      const hasCity = Number.isFinite(st.latitude) && Number.isFinite(st.longitude);
      if (hasCity) drawForecast(body, st);
      else {
        const empty = document.createElement("div"); empty.className = "weather-empty";
        const art = document.createElement("span"); art.className = "weather-glyph"; art.setAttribute("aria-hidden", "true"); art.innerHTML = icon("cloud-sun");
        empty.append(art, text("strong", "", t("focus.noCity")), text("span", "", t("weather.emptyHint")));
        body.appendChild(empty);
      }
      // A configured widget opens its forecast, with location editing on demand.
      let location = body;
      if (hasCity) {
        location = document.createElement("details"); location.className = "weather-location-settings";
        const summary = document.createElement("summary"); summary.innerHTML = icon("search"); summary.append(text("span", "", t("widgetFlow.changeCity"))); location.append(summary); body.append(location);
      }
      // City search: one field, Enter or the button searches, results are rows.
      const form = document.createElement("form"); form.className = "weather-search"; form.setAttribute("role", "search");
      const lens = document.createElement("span"); lens.className = "weather-search-icon"; lens.setAttribute("aria-hidden", "true"); lens.innerHTML = icon("search");
      const input = document.createElement("input"); input.type = "search"; input.placeholder = t("weather.searchCity");
      input.setAttribute("aria-label", t("focus.city")); input.maxLength = 100; input.autocomplete = "off"; input.spellcheck = false;
      const submit = document.createElement("button"); submit.type = "submit"; submit.className = "weather-search-go";
      submit.innerHTML = icon("chevron-right"); submit.title = t("focus.search"); submit.setAttribute("aria-label", t("focus.search"));
      form.append(lens, input, submit); location.appendChild(form);
      const results = document.createElement("ul"); results.className = "weather-results"; results.setAttribute("aria-live", "polite"); location.appendChild(results);
      const status = (message) => { results.replaceChildren(); if (message) results.appendChild(text("li", "weather-results-note", message)); };
      form.addEventListener("submit", async (event) => {
        event.preventDefault();
        const query = input.value.trim(); if (!query || submit.disabled) return;
        submit.disabled = true; form.setAttribute("aria-busy", "true"); status("…");
        try {
          const cities = await weatherSearch(query);
          if (disposed) return;
          status(cities.length ? "" : t("weather.noResults"));
          for (const city of cities) {
            const place = [city.admin1, city.country].filter(Boolean).join(", ");
            const row = document.createElement("li");
            const pick = document.createElement("button"); pick.type = "button"; pick.className = "weather-result";
            pick.setAttribute("aria-label", [city.name, place].filter(Boolean).join(", "));
            const current = st.latitude === city.latitude && st.longitude === city.longitude;
            if (current) pick.setAttribute("aria-current", "true");
            pick.append(text("strong", "", city.name), text("span", "", place));
            if (current) { const tick = document.createElement("span"); tick.className = "weather-result-tick"; tick.setAttribute("aria-hidden", "true"); tick.innerHTML = icon("check"); pick.appendChild(tick); }
            pick.addEventListener("click", () => update({ city: city.name, latitude: city.latitude, longitude: city.longitude }));
            row.appendChild(pick); results.appendChild(row);
          }
        } catch (_) { if (!disposed) status(t("focus.weatherError")); }
        finally { submit.disabled = false; form.removeAttribute("aria-busy"); }
      });
      // Units as a two-way switch rather than a dropdown.
      const footer = document.createElement("div"); footer.className = "weather-footer";
      const unitGroup = document.createElement("div"); unitGroup.className = "weather-units"; unitGroup.setAttribute("role", "radiogroup"); unitGroup.setAttribute("aria-label", t("weather.units"));
      const chosen = st.units === "fahrenheit" ? "fahrenheit" : "celsius";
      for (const [unit, label] of [["celsius", "°C"], ["fahrenheit", "°F"]]) {
        const option = document.createElement("button"); option.type = "button"; option.textContent = label;
        option.setAttribute("role", "radio"); option.setAttribute("aria-checked", String(unit === chosen)); option.title = t(`premium.${unit}`);
        option.setAttribute("aria-label", t(`premium.${unit}`)); option.tabIndex = unit === chosen ? 0 : -1;
        option.addEventListener("click", () => { if (unit !== chosen) update({ units: unit }); });
        option.addEventListener("keydown", (event) => {
          if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
          event.preventDefault(); update({ units: chosen === "celsius" ? "fahrenheit" : "celsius" }).then(() => panel.querySelector('.weather-units [aria-checked="true"]')?.focus());
        });
        unitGroup.appendChild(option);
      }
      const privacy = document.createElement("p"); privacy.className = "weather-privacy";
      const shield = document.createElement("span"); shield.setAttribute("aria-hidden", "true"); shield.innerHTML = icon("shield");
      privacy.append(shield, text("span", "", t("weather.privacy")));
      footer.append(unitGroup, privacy); body.appendChild(footer);
    },
  };
  const glyph = (code, isDay) => {
    const kind = weatherKind(code, isDay);
    const el = document.createElement("span"); el.className = "weather-glyph"; el.innerHTML = icon(kind.icon);
    el.setAttribute("role", "img"); el.setAttribute("aria-label", t(kind.label)); el.title = t(kind.label);
    return el;
  };
  const text = (tag, className, value) => { const el = document.createElement(tag); el.className = className; el.textContent = value; return el; };
  const rainChance = (value) => {
    // Below 20% the figure is noise; leave the cell quiet.
    if (!(Number(value) >= 20)) return text("span", "weather-rain", "");
    const el = text("span", "weather-rain", `${Math.round(value)}%`); el.setAttribute("aria-label", `${t("weather.rainChance")} ${Math.round(value)}%`);
    return el;
  };
  function drawForecast(body, st) {
    const box = document.createElement("div"); box.className = "weather-forecast is-loading"; box.setAttribute("aria-busy", "true");
    box.append(text("div", "weather-skeleton", ""), text("div", "weather-skeleton", ""), text("div", "weather-skeleton", ""));
    body.appendChild(box);
    loadForecast(weatherForecast, st.latitude, st.longitude).then((data) => {
      if (disposed || !box.isConnected) return;
      const lang = curLang(), units = st.units;
      box.replaceChildren(); box.removeAttribute("aria-busy"); box.classList.remove("is-loading");
      const now = document.createElement("div"); now.className = "weather-now";
      const detail = document.createElement("div"); detail.className = "weather-detail";
      detail.append(text("strong", "weather-city", st.city || t("w.weather")), text("span", "", t(weatherKind(data?.now?.code).label)));
      if (data?.today) detail.append(text("span", "weather-range", `${t("weather.high")} ${formatDegrees(data.today.max, units)} · ${t("weather.low")} ${formatDegrees(data.today.min, units)}`));
      now.append(glyph(data?.now?.code, data?.now?.isDay), text("span", "weather-temp", formatDegrees(data?.now?.temperature, units)), detail);
      box.appendChild(now);
      const hours = Array.isArray(data?.hours) ? data.hours : [];
      if (hours.length) {
        box.appendChild(text("p", "weather-heading", t("weather.nextHours")));
        const list = document.createElement("ol"); list.className = "weather-hours";
        for (const hour of hours) {
          const row = document.createElement("li");
          row.append(text("span", "weather-when", formatHour(hour.time, lang)), glyph(hour.code, hour.isDay), text("span", "weather-value", formatDegrees(hour.temperature, units)), rainChance(hour.precipitation));
          list.appendChild(row);
        }
        box.appendChild(list);
      }
      const days = Array.isArray(data?.days) ? data.days : [];
      if (days.length) {
        box.appendChild(text("p", "weather-heading", t("weather.nextDays")));
        const list = document.createElement("ol"); list.className = "weather-days";
        for (const day of days) {
          const row = document.createElement("li");
          row.append(text("span", "weather-when", formatWeekday(day.date, lang)), glyph(day.code), rainChance(day.precipitation), text("span", "weather-value", `${formatDegrees(day.min, units)} / ${formatDegrees(day.max, units)}`));
          list.appendChild(row);
        }
        box.appendChild(list);
      }
    }, () => {
      if (disposed || !box.isConnected) return;
      box.removeAttribute("aria-busy"); box.classList.remove("is-loading"); box.classList.add("is-error");
      box.replaceChildren(text("span", "", t("focus.weatherError")));
      const retry = document.createElement("button"); retry.type = "button"; retry.className = "productivity-button"; retry.textContent = t("focus.retry");
      retry.addEventListener("click", () => draw()); box.appendChild(retry);
    });
  }
  panel.addEventListener("keydown", (event) => {
    if (!(SECTIONS[item.widget] || []).includes("calendar") || !["PageUp", "PageDown", "Home"].includes(event.key)) return;
    event.preventDefault();
    monthOffset = event.key === "Home" ? 0 : monthOffset + (event.key === "PageDown" ? 1 : -1);
    draw();
  });
  draw();
  return panel;
}
