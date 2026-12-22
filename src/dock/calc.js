/* What the launcher works out while you type: sums, percentages and unit
   conversions. A small parser, never `eval`; nothing leaves the PC. */
import { convert, naturalTarget, unitOf } from "./units.js";

/** "1.234,5" and "1,234.5" both mean 1234.5. With one kind of separator, it
 *  groups thousands only where the language writes them that way. */
export function readNumber(text, group = ",") {
  const dot = text.lastIndexOf("."), comma = text.lastIndexOf(",");
  if (dot >= 0 && comma >= 0) {
    const decimal = dot > comma ? "." : ",";
    return Number(text.replaceAll(decimal === "." ? "," : ".", "").replace(decimal, "."));
  }
  const sep = dot >= 0 ? "." : comma >= 0 ? "," : "";
  if (!sep) return Number(text);
  const parts = text.split(sep);
  const thousands = parts.slice(1).every((part) => part.length === 3) && parts[0].length <= 3 && parts[0] !== "0" && (parts.length > 2 || sep === group);
  if (thousands) return Number(parts.join(""));
  return parts.length === 2 ? Number(parts.join(".")) : NaN;
}

const FUNCTIONS = { sqrt: Math.sqrt, raiz: Math.sqrt, abs: Math.abs, round: Math.round, sin: (v) => Math.sin(v * Math.PI / 180), cos: (v) => Math.cos(v * Math.PI / 180), tan: (v) => Math.tan(v * Math.PI / 180), log: Math.log10, ln: Math.log };

function tokens(text, group) {
  const out = [];
  const source = text.toLowerCase().replaceAll("×", "*").replaceAll("·", "*").replaceAll("÷", "/").replaceAll("−", "-").replaceAll("√", "sqrt").replaceAll("π", "pi");
  const pattern = /\s*(?:(\d[\d.,]*\d|\d)|([a-z]+)|([-+*/^()%x]))/y;
  while (pattern.lastIndex < source.length) {
    const from = pattern.lastIndex;
    const m = pattern.exec(source);
    if (!m) return source.slice(from).trim() ? null : out;
    if (m[1]) {
      const value = readNumber(m[1], group);
      if (!Number.isFinite(value)) return null;
      out.push({ value });
    } else if (m[2] === "x") out.push({ op: "*" });
    else if (m[2] === "pi") out.push({ value: Math.PI, sign: true });
    else if (m[2]) {
      if (!FUNCTIONS[m[2]]) return null;
      out.push({ fn: m[2] });
    } else out.push({ op: m[3] });
  }
  return out;
}

/** The value of a sum, or null. "80 + 15%" is 92, as on any calculator. */
export function calculate(text, group = ",") {
  const list = tokens(text, group);
  if (!list?.length) return null;
  let at = 0, depth = 0;
  const op = (...ops) => ops.includes(list[at]?.op) && list[at++].op;
  // Each level answers `{ v, percent }`; a percentage waits to see of what.
  const sum = () => {
    let left = product();
    for (let sign = op("+", "-"); sign; sign = op("+", "-")) {
      const right = product();
      const by = right.percent ? left.v * right.v : right.v;
      left = { v: sign === "+" ? left.v + by : left.v - by };
    }
    return left;
  };
  const product = () => {
    let left = power();
    for (;;) {
      const sign = op("*", "/");
      // "2(3+4)" and "2 pi" multiply; "2 3" is not a sum.
      const next = list[at];
      if (!sign && !(next && (next.op === "(" || next.fn || next.sign))) return left;
      const right = power();
      left = { v: sign === "/" ? left.v / right.v : left.v * right.v };
    }
  };
  const power = () => {
    const negative = op("-") ? -1 : (op("+"), 1);
    const base = value();
    if (op("^")) return { v: negative * base.v ** power().v };
    return { ...base, v: negative * base.v };
  };
  const value = () => {
    const token = list[at++];
    if (!token || ++depth > 200) throw new Error("incomplete");
    let v;
    if (token.value !== undefined) v = token.value;
    else if (token.fn) v = FUNCTIONS[token.fn](value().v);
    else if (token.op === "(") { v = sum().v; if (!op(")")) throw new Error("unclosed"); } else throw new Error("unexpected");
    return op("%") ? { v: v / 100, percent: true } : { v };
  };
  try {
    const { v } = sum();
    return at === list.length && Number.isFinite(v) ? v : null;
  } catch (_) { return null; }
}

const OF = "(?:de|del|of|von|d['’])";
const TO = "(?:a|en|to|in|para|em|vers|nach|zu|->|→|=)";
const PERCENT_OF = new RegExp(`^(.+?)\\s*%\\s*${OF}\\s*(.+)$`, "i");
const AMOUNT = /^(.*?[\d)])\s*([a-zA-Zà-ÿÀ-ß°º"][^\d\s]*[23²³]?(?:\/[a-z]+)?|°\s?[cf])$/;

/** Up to 10 figures, without the dust of binary fractions. */
export function writeNumber(value, lang, figures = 10) {
  const size = Math.abs(value);
  if (size && (size >= 1e15 || size < 1e-6)) return value.toExponential(6).replace(/\.?0+e/, "e").replace("e+", "e");
  const digits = size >= 1 ? Math.max(0, figures - Math.floor(Math.log10(size) + 1)) : figures > 6 ? 8 : 6;
  return new Intl.NumberFormat(lang, { maximumFractionDigits: Math.min(digits, 8) }).format(value);
}

/** What `query` works out to: `{ text, copy, from }`, or null when it is just
 *  something to look for. `copy` has no thousands separators, for pasting. */
export function answer(query, lang = "en") {
  const text = query.trim().replace(/=$/, "").trim();
  if (!/\d/.test(text) || text.length > 200) return null;
  const group = new Intl.NumberFormat(lang).formatToParts(12345.6).find((part) => part.type === "group")?.value === "." ? "." : ",";
  const decimal = group === "." ? "," : ".";
  const result = (value, unit = "") => {
    // A conversion reads better short; what is copied keeps the rest.
    const shown = writeNumber(value, lang, unit ? 6 : 10);
    const raw = /e/.test(shown) ? shown : new Intl.NumberFormat("en", { useGrouping: false, maximumFractionDigits: 8 }).format(Number(value.toPrecision(12))).replace(".", decimal);
    return { text: unit ? `${shown} ${unit}` : shown, copy: raw, from: text };
  };

  const part = PERCENT_OF.exec(text);
  if (part) {
    const [a, b] = [calculate(part[1], group), calculate(part[2], group)];
    return a == null || b == null ? null : result((a / 100) * b);
  }

  // "10 km a millas", or "10 km" on its own.
  const pieces = new RegExp(`^(.+?)\\s+${TO}\\s+(.+)$`, "i").exec(text);
  for (const [left, target] of [pieces ? [pieces[1], pieces[2]] : null, [text, null]].filter(Boolean)) {
    const amount = AMOUNT.exec(left.trim());
    const from = amount && unitOf(amount[2]);
    const to = target ? unitOf(target) : from && naturalTarget(from);
    if (!from || !to || from === to) continue;
    const value = calculate(amount[1], group);
    const converted = value == null ? null : convert(value, from, to);
    if (converted != null) return result(converted, to.symbol);
  }

  // A number alone, a date or a phone number is something to look for.
  if (/^[\d.,\s]+$/.test(text) || /^\d+(?:[-/.]\d+){2,}$/.test(text) || /^\d+-\d+$/.test(text.replace(/\s/g, "")) && !/\s/.test(text)) return null;
  const value = calculate(text, group);
  return value == null ? null : result(value);
}
