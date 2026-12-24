/* What the bar drawn by Rust shows and says, taken from the pages' own sources
   so there is only one of each: the glyphs of icons.js and the group library,
   and the texts of the five languages. `npm run bar:assets` writes the copies
   again after changing any of them; `--check` only says whether they are the
   same. */
import { KINDS, NATURAL } from "../src/dock/units.js";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ICON_LIBRARY, libGlyphSVG } from "../src/icon-library.js";
import { icon } from "../src/icons.js";
import { MEDIA_SVG } from "../src/dock/widget-view.js";
import { SEARCH_ALIASES, SEARCH_INDEX, SEARCH_PARENT } from "../src/settings/search.js";

const LANGUAGES = ["en", "es", "pt", "fr", "de"];
const LOCALES = { en: "en-US", es: "es-ES", pt: "pt-BR", fr: "fr-FR", de: "de-DE" };
const GLYPHS = [
  "activity", "ai-claude", "ai-claude-app", "ai-cursor", "ai-hermes", "ai-openai", "ai-opencode", "battery", "bluetooth", "calendar", "camera",
  "chevron-right", "clipboard", "clock", "cloud-sun", "cpu", "device-keyboard", "disk", "download", "external", "folder", "gamepad", "globe",
  "grid", "headphones", "lightbulb", "lock", "memory", "mic", "moon", "mouse", "music", "note", "pencil", "plus", "refresh", "settings", "sparkles",
  "timer", "tray", "trash", "volume", "wifi", "x", "zap",
];
const TEXTS = [
  "folder.gallery", "folder.icons", "folder.list", "folder.when.month", "folder.when.older", "folder.when.today", "folder.when.week", "folder.when.yesterday",
  "refine.large", "refine.list", "refine.medium", "refine.small", "finish.acrylic", "finish.clear", "finish.glass", "finish.mica", "finish.none", "finish.solid", "hub.size.medium", "hub.size.small", "hub.size.wide",
  "a11y.dock", "a11y.running", "a11y.runningWindows", "a11y.unread", "aw.notOpen", "aw.window", "aw.windows", "clip.empty", "clip.image",
  "conn.noAdapter", "conn.off", "conn.offline", "conn.on", "conn.open", "dev.charging", "dev.disconnected", "dl.done", "dl.drop", "dl.failed",
  "dock.attention", "dock.emptyAdd", "drag.makeGroup", "drop.addTo", "focus.allDone", "focus.finished", "focus.noCity", "focus.weatherError",
  "group.new", "hex.dictate", "hex.listening", "hint.pickWindow", "m.newWindow", "m.pin", "m.remove", "m.separator", "m.settings", "notch.agentError",
  "notch.agentPaused", "notch.agentWorking", "notch.batteryLow", "notch.focusDone", "notch.muted", "notes.count", "overhaul.addWidget", "panelFlow.notDetected", "perr.appInstaller", "refine.estimate",
  "rgb.off", "sessions.activity", "sessions.idle", "suggest.after", "suggest.hour", "trash.name", "up.none", "up.some", "w.ai", "w.aiBlock",
  "w.aiBlockElapsed", "w.aiIdle", "w.aiLocal", "w.aiMonth", "w.aiNone", "w.aiQuotaUnknown", "w.aiRemaining", "w.aiResets", "w.aiTokens", "w.aiWeek",
  "w.aiWeekTokens", "w.battery", "w.bluetooth", "w.calendar", "w.clipboard", "w.clock", "w.collector", "w.devices", "w.devicesNone", "w.disk",
  "w.focus", "w.lighting", "w.media", "w.mediaIdle", "w.muted", "w.net", "w.notes", "w.notesEmpty", "w.system", "w.updates", "w.volume",
  "w.weather", "w.wifi", "w.winsettings", "widget.lightingDesc", "widget.winsettingsDesc",
];

/** Without its size, nor what only a page needs to be told. */
const glyph = (text) => text.replace(/^<svg([^>]*)>/, (_, root) =>
  `<svg xmlns="http://www.w3.org/2000/svg"${root.replace(/ (aria-hidden|focusable|class|role|width|height|xmlns)="[^"]*"/g, "")}>`);

/** How a language writes dates, so Rust writes them just as the pages do. */
function dates(lang) {
  const locale = LOCALES[lang], day = (n) => new Date(2026, 1, 1 + n); // a Sunday
  const names = (length) => Array.from({ length: 7 }, (_, n) => day(n).toLocaleDateString(locale, { weekday: length }));
  const months = (length, more) => Array.from({ length: 12 }, (_, n) => {
    const parts = new Intl.DateTimeFormat(locale, { ...more, month: length }).formatToParts(new Date(2026, n, 9));
    return parts.find((part) => part.type === "month").value;
  });
  const pattern = (options) => new Intl.DateTimeFormat(locale, options).formatToParts(new Date(2026, 1, 9))
    .map(({ type, value }) => (type === "literal" ? value : `{${type}}`)).join("");
  return {
    weekdays: names("short"), longWeekdays: names("long"),
    months: months("short", { weekday: "short", day: "numeric" }), longMonths: months("long", { day: "numeric" }),
    monthNames: Array.from({ length: 12 }, (_, n) => new Date(2026, n, 9).toLocaleDateString(locale, { month: "long" })),
    now: new Intl.RelativeTimeFormat(locale, { numeric: "auto", style: "short" }).format(0, "second"),
    ago: ["minute", "hour", "day"].map((unit) => [1, 5].map((many) => new Intl.RelativeTimeFormat(locale, { numeric: "auto", style: "short" }).format(-many, unit).replace("5", "{n}"))),
    date: pattern({ weekday: "short", day: "numeric", month: "short" }),
    dayMonth: pattern({ day: "numeric", month: "long" }), monthWeekday: pattern({ month: "short", weekday: "short" }),
    dayShort: pattern({ day: "numeric", month: "short" }),
    units: ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"].map((unit) => new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "short" })
      .formatToParts(5).find((part) => part.type === "unit").value),
    group: new Intl.NumberFormat(locale).formatToParts(12345.6).find((part) => part.type === "group").value,
    decimal: new Intl.NumberFormat(locale).formatToParts(1.5).find((part) => part.type === "decimal").value,
    halves: new Intl.DateTimeFormat(locale, { hour: "2-digit" }).resolvedOptions().hour12 ? ["AM", "PM"] : null,
  };
}

/* What the sources themselves name: any literal that is a text or a glyph of
   ours. The lists above are for the names that are put together. */
const sources = new URL("../src-tauri/src/bar/", import.meta.url);
const rust = readdirSync(sources, { recursive: true }).map((name) => name.replaceAll("\\", "/")).filter((name) => name.endsWith(".rs"));
const literals = new Set(rust
  .flatMap((name) => [...readFileSync(new URL(name, sources), "utf8").matchAll(/"([a-z][\w.-]*)"/gi)].map((match) => match[1])));
const { default: english } = await import("../src/locales/en.js");
const warn = console.warn;
console.warn = () => {}; // most literals are no glyph, and that is fine
const nothing = icon("no-such-glyph");
for (const name of literals) {
  if (name in english && !TEXTS.includes(name)) TEXTS.push(name);
  if (!name.includes(".") && !GLYPHS.includes(name) && icon(name) !== nothing) GLYPHS.push(name);
}
console.warn = warn;
// What can be looked for in Settings.
for (const key of [...SEARCH_INDEX.map(([key]) => key), ...Object.entries(SEARCH_PARENT).flat()]) if (!TEXTS.includes(key)) TEXTS.push(key);
GLYPHS.push("app"); // what icon() gives for a name it does not know
// And the texts whose names are put together: "launcher.k.{id}".
for (const name of rust) {
  for (const [, start, end] of readFileSync(new URL(name, sources), "utf8").replace(/\.of\(\s*"([a-z]+)",/g, '"$1.{value}"').matchAll(/"([a-z][\w.]*\.)\{\w+\}([\w.]*)"/gi)) {
    for (const key of Object.keys(english)) if (key.startsWith(start) && key.endsWith(end) && !TEXTS.includes(key)) TEXTS.push(key);
  }
}
TEXTS.sort(); GLYPHS.sort();

const glyphs = {};
for (const name of GLYPHS) glyphs[name] = glyph(icon(name));
for (const name of ICON_LIBRARY) glyphs[`lib:${name}`] = glyph(libGlyphSVG(name));
// Direct2D reads no style sheet: each shape says its own colour.
const logo = readFileSync(new URL("../assets/brand/svg/isotype.svg", import.meta.url), "utf8");
const paints = Object.fromEntries([...logo.matchAll(/\.(cls-\d+)\s*\{\s*fill:\s*(#\w+)/g)].map(([, name, fill]) => [name, fill]));
glyphs["brand:logo"] = logo.replace(/<\?xml[^>]*>\s*/, "").replace(/<defs>[\s\S]*?<\/defs>/, "").replace(/ (id|data-name)="[^"]*"/g, "")
  .replace(/class="(cls-\d+)"/g, (_, name) => `fill="${paints[name]}"`).replace(/>\s+</g, "><").trim();
for (const [name, text] of Object.entries(MEDIA_SVG)) glyphs[`media:${name}`] = glyph(text);
const words = {};
for (const lang of LANGUAGES) {
  const { default: all } = await import(`../src/locales/${lang}.js`);
  const missing = TEXTS.filter((key) => !(key in all));
  if (missing.length) throw new Error(`${lang} has no ${missing.join(", ")}`);
  words[lang] = { text: Object.fromEntries(TEXTS.map((key) => [key, all[key]])), dates: dates(lang) };
}

const folder = new URL("../src-tauri/src/bar/", import.meta.url);
// Every unit with the names people give it, as the launcher reads them.
const units = { natural: NATURAL, units: Object.entries(KINDS).flatMap(([kind, rows]) => rows.map(([symbol, factor, short, names]) =>
  ({ kind, symbol, factor: factor ?? 0, names: `${short} ${names}`.split(" ").filter(Boolean) }))) };
// What the last versions brought, as the pages tell it.
const { setLang, ensureLang } = await import("../src/i18n.js");
const { currentRelease, previousReleases, formatReleaseDate } = await import("../src/release-notes.js");
const news = {};
for (const lang of LANGUAGES) {
  await ensureLang(lang); setLang(lang);
  news[lang] = [currentRelease(), ...previousReleases()].slice(0, 4).map(({ version, date, headline, sections }) => ({ version, date: formatReleaseDate(date, LOCALES[lang]), headline, sections: sections.map(({ icon: name, title, notes }) => [{ performance: "zap", undo: "take-out" }[name] || name, title, notes]) }));
  for (const name of news[lang].flatMap((one) => one.sections.map(([glyphName]) => glyphName))) glyphs[name] ||= glyph(icon(name));
}
const search = { index: SEARCH_INDEX.map(([key, page]) => [key, page, SEARCH_ALIASES[key] || ""]), parents: SEARCH_PARENT };
const files = { "search.json": search, "news.json": news, "glyphs.json": glyphs, "words.json": words, "units.json": units };
const stale = [];
for (const [name, value] of Object.entries(files)) {
  const file = fileURLToPath(new URL(name, folder)), next = `${JSON.stringify(value, null, 1)}\n`;
  let now = "";
  try { now = readFileSync(file, "utf8").replace(/\r\n/g, "\n"); } catch { /* the first time */ }
  if (now === next) continue;
  if (process.argv.includes("--check")) stale.push(name);
  else { writeFileSync(file, next); console.log(`${name}: ${Object.keys(value).length} entries, ${Math.round(next.length / 1024)} KB`); }
}
if (stale.length) { console.error(`The bar's ${stale.join(" and ")} are old: run "npm run bar:assets".`); process.exit(1); }
