/* Texts in the person's language. English ships in every window as the
   fallback; any other language is a file of its own, loaded when chosen, so a
   window never carries the ones nobody is reading. */
import en from "./locales/en.js";

const PACKS = {
  es: () => import("./locales/es.js"),
  pt: () => import("./locales/pt.js"),
  fr: () => import("./locales/fr.js"),
  de: () => import("./locales/de.js"),
};
export const LANGS = ["en", ...Object.keys(PACKS)];

const dict = { en };
/** Texts only some windows need, registered by who shows them. */
const extra = [];
export function addTexts(english, packs) { Object.assign(en, english); extra.push(packs); }

async function load(name) {
  const parts = await Promise.all([PACKS[name], ...extra.map((packs) => packs[name])].map((pack) => pack()));
  return Object.assign({}, ...parts.map((part) => part.default));
}
let lang = "en";
let generation = 0;

/** The closest language there is: "pt-BR" → "pt", anything unknown → "en". */
export function resolveLang(value) {
  if (LANGS.includes(value)) return value;
  const system = (typeof navigator !== "undefined" ? navigator.language : "") || "en";
  const base = system.toLowerCase().split("-")[0];
  return LANGS.includes(base) ? base : "en";
}

/** Load a language and switch to it, unless another was chosen meanwhile. */
export async function ensureLang(value) {
  const mine = ++generation;
  const wanted = resolveLang(value);
  if (!dict[wanted]) {
    try { dict[wanted] = await load(wanted); } catch (_) { /* English until the next try */ }
  }
  if (mine === generation) setLang(wanted);
}

export function setLang(value) {
  generation += 1;
  lang = resolveLang(value);
  // Screen readers pronounce the page in the language it says it is in.
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

export function t(key) {
  return dict[lang]?.[key] || en[key] || key;
}

export function curLang() {
  return lang;
}
