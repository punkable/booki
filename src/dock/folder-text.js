/* How a file's date and size read. */
import { curLang } from "../i18n.js";

const DAY = 86400000;

/** The heading a file goes under when the newest come first. */
export function whenOf(modified, now = Date.now()) {
  const today = new Date(now); today.setHours(0, 0, 0, 0);
  const at = modified * 1000;
  if (at >= today.getTime()) return "today";
  if (at >= today.getTime() - DAY) return "yesterday";
  if (at >= today.getTime() - 6 * DAY) return "week";
  if (at >= today.getTime() - 30 * DAY) return "month";
  return "older";
}

/** "2,4 MB" in the person's language. */
export function sizeText(bytes, lang = curLang()) {
  if (!(bytes >= 0)) return "";
  const units = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"];
  const at = bytes < 1000 ? 0 : Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const value = bytes / 1024 ** Math.max(at, 0);
  return new Intl.NumberFormat(lang, { style: "unit", unit: units[at], unitDisplay: at ? "short" : "long", maximumFractionDigits: value < 10 && at ? 1 : 0 }).format(value);
}

/** "hace 5 min", "ayer", "3 dic". */
export function dateText(modified, lang = curLang(), now = Date.now()) {
  if (!modified) return "";
  const minutes = Math.round((now - modified * 1000) / 60000);
  const ago = new Intl.RelativeTimeFormat(lang, { numeric: "auto", style: "short" });
  if (minutes < 60) return ago.format(-Math.max(0, minutes), "minute");
  const when = whenOf(modified, now);
  if (when === "today") return ago.format(-Math.round(minutes / 60), "hour");
  if (when === "yesterday") return ago.format(-1, "day");
  const date = new Date(modified * 1000);
  return date.toLocaleDateString(lang, { day: "numeric", month: "short", ...(date.getFullYear() === new Date(now).getFullYear() ? {} : { year: "numeric" }) });
}
