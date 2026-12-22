/* Tasks with a time. `task.remind` is `{ at: "09:30", days: [1, 3], date }`:
   the days it repeats on (0 = Sunday), none meaning once, and the first day it
   can ring. Rust does the ringing (reminders.rs). */
import { t, curLang } from "../i18n.js";

const two = (n) => String(n).padStart(2, "0");
export const dayKey = (date) => `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;

/** "9:5", "9.30", "21h15" → "09:05", "09:30", "21:15"; null when it is no time. */
export function parseTime(text) {
  const m = /^\s*(\d{1,2})\s*[:.h]\s*(\d{1,2})\s*$/i.exec(String(text || ""));
  if (!m || Number(m[1]) > 23 || Number(m[2]) > 59) return null;
  return `${two(m[1])}:${two(m[2])}`;
}

/** A reminder for that time: today if it is still ahead, or the next day it can be. */
export function makeReminder(at, days = [], now = new Date()) {
  const [hours, minutes] = at.split(":").map(Number);
  const first = new Date(now.getFullYear(), now.getMonth(), now.getDate(), hours, minutes);
  if (first <= now) first.setDate(first.getDate() + 1);
  return { at, days: [...days].sort((a, b) => a - b), date: dayKey(first) };
}

/** "Call Ana 17:30" → the text and its time. A time alone stays a text. */
export function splitTime(text, now = new Date()) {
  const m = /^(.+?)\s+(\d{1,2}[:.h]\d{2})$/i.exec(text.trim());
  const at = m && parseTime(m[2]);
  return at ? { text: m[1].trim(), remind: makeReminder(at, [], now) } : { text: text.trim() };
}

/** One that repeats is only done for the day it was ticked off. */
export const taskDone = (task, now = new Date()) => !!task.done && (!task.remind?.days?.length || task.doneOn === dayKey(now));
export const markDone = (task, done, now = new Date()) => ({ ...task, done, doneOn: done ? dayKey(now) : "", ...(task.remind?.snooze ? { remind: { ...task.remind, snooze: 0 } } : {}) });

const dayName = (day, style) => new Intl.DateTimeFormat(curLang(), { weekday: style }).format(new Date(2026, 9, 11 + day));
export const weekdays = (first = 1) => Array.from({ length: 7 }, (_, i) => { const day = (first + i) % 7; return { day, short: dayName(day, "narrow"), name: dayName(day, "long") }; });

/** "Today 09:30", "Mon Wed · 09:30", "Every day · 09:30". */
export function reminderLabel(remind, now = new Date()) {
  const { at, days = [], date } = remind;
  if (days.length === 7) return `${t("remind.everyDay")} · ${at}`;
  if (days.length) return `${weekdays().filter(({ day }) => days.includes(day)).map(({ day }) => dayName(day, "short")).join(" ")} · ${at}`;
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  if (date === dayKey(now)) return `${t("focus.today")} ${at}`;
  if (date === dayKey(tomorrow)) return `${t("remind.tomorrow")} ${at}`;
  return `${new Date(`${date}T00:00`).toLocaleDateString(curLang(), { day: "numeric", month: "short" })} ${at}`;
}

/** Whether it rings on that calendar day. */
export function ringsOn({ days = [], date }, day) {
  const key = dayKey(day);
  return days.length ? key >= date && days.includes(day.getDay()) : key === date;
}

/** The next time it rings, or null once it is behind. */
export function nextRing(remind, now = new Date()) {
  const [hours, minutes] = remind.at.split(":").map(Number);
  if (!remind.days?.length) { const once = new Date(`${remind.date}T${remind.at}`); return once > now ? once : null; }
  for (let i = 0; i <= 7; i++) {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + i, hours, minutes);
    if (day > now && ringsOn(remind, day)) return day;
  }
  return null;
}

/** Every reminder still to come on the dock, soonest first. */
export function upcoming(pins, now = new Date()) {
  const out = [];
  const look = (items) => {
    for (const item of items || []) {
      look(item.children);
      for (const task of item.style?.tasks || []) {
        if (!task.remind || (task.done && !task.remind.days?.length)) continue;
        const when = nextRing(task.remind, now);
        if (when) out.push({ text: task.text, remind: task.remind, when });
      }
    }
  };
  look(pins);
  return out.sort((a, b) => a.when - b.when);
}
