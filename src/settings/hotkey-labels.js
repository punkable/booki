/* Shortcut key names as Windows shows them in each language. Display only:
   the stored shortcut keeps the English names the backend parses
   ("Ctrl+Shift+Space"). Keys without an entry are shown as stored. */

/** @type {Record<string, Record<string, string>>} */
const KEY_NAMES = {
  en: { Super: "Win", Escape: "Esc" },
  es: { Super: "Win", Shift: "Mayús", Space: "Espacio", Enter: "Entrar", Backspace: "Retroceso", Delete: "Supr", Insert: "Insert", Home: "Inicio", End: "Fin", PageUp: "RePág", PageDown: "AvPág", Escape: "Esc" },
  pt: { Super: "Win", Space: "Espaço", Escape: "Esc" },
  fr: { Super: "Win", Shift: "Maj", Space: "Espace", Enter: "Entrée", Backspace: "Retour arrière", Delete: "Suppr", Insert: "Inser", Home: "Origine", End: "Fin", PageUp: "Pg préc", PageDown: "Pg suiv", Escape: "Échap" },
  de: { Super: "Win", Ctrl: "Strg", Shift: "Umschalt", Space: "Leertaste", Enter: "Eingabe", Backspace: "Rücktaste", Delete: "Entf", Insert: "Einfg", Home: "Pos1", End: "Ende", PageUp: "Bild auf", PageDown: "Bild ab", Escape: "Esc" },
};

/** One key's name in `lang`.
 * @param {string} key @param {string} lang */
export function keyLabel(key, lang) {
  return (KEY_NAMES[lang] || KEY_NAMES.en)[key] || KEY_NAMES.en[key] || key;
}

/** A stored shortcut such as "Ctrl+Alt+Space" in `lang`.
 * @param {string|null|undefined} value @param {string} lang */
export function formatHotkey(value, lang) {
  if (!value) return "";
  return value.split("+").map((key) => keyLabel(key, lang)).join("+");
}

/** @type {Record<string, string>} */
const SYMBOLS = { Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\", Semicolon: ";", Quote: "'", Backquote: "`", Comma: ",", Period: ".", Slash: "/" };

/** The accelerator for a key press, or "" while it is not a full shortcut.
 *  Digits and symbols go by the key itself: with Shift held, `key` is the
 *  other character on it ("!" for 1), which Windows cannot register.
 * @param {{ key: string, code?: string, ctrlKey?: boolean, altKey?: boolean, shiftKey?: boolean, metaKey?: boolean }} e */
export function hotkeyFromEvent(e) {
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  if (["Control", "Alt", "AltGraph", "Shift", "Meta", "Dead"].includes(e.key) || !mods.length) return "";
  const code = String(e.code || "");
  const digit = /^Digit(\d)$/.exec(code);
  const letter = /^[a-z]$/i.test(e.key) ? e.key : /^Key([A-Z])$/.exec(code)?.[1];
  const key = digit?.[1] || letter?.toUpperCase() || SYMBOLS[code] || (e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key);
  return [...mods, key].join("+");
}
