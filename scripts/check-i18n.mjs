/* Verify localization health:
     1. every language defines the same keys,
     2. every key the code names exists, in a t("…") call or in a table, and
     3. every key is used somewhere, so deleted features take their texts along.

   All fatal. A typo in (2) ships a raw key like "be.reveal"; a gap in (1)
   silently falls back to English, which looks deliberate. */
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const ROOT = process.cwd();
const REFERENCE = "en"; // the language t() ultimately falls back to

const dicts = {};
const texts = async (...file) => (await import(pathToFileURL(path.join(ROOT, "data/locales", ...file)).href)).default;
for (const file of fs.readdirSync(path.join(ROOT, "data/locales")).filter((name) => name.endsWith(".js"))) {
  // The release notes are a file of their own per language.
  dicts[path.basename(file, ".js")] = { ...(await texts(file)), ...(await texts("releases", file)) };
}
const langs = Object.keys(dicts).sort();
if (!dicts[REFERENCE]) {
  console.error(`i18n check failed: no "${REFERENCE}" dictionary`);
  process.exit(1);
}

// Union of every key defined anywhere — a key only present in Spanish is still
// a key the product uses, so it must exist everywhere.
const allKeys = new Set();
for (const l of langs) for (const k of Object.keys(dicts[l])) allKeys.add(k);

const missing = {}; // lang -> [keys]
for (const l of langs) {
  const have = new Set(Object.keys(dicts[l]));
  const gaps = [...allKeys].filter((k) => !have.has(k)).sort();
  if (gaps.length) missing[l] = gaps;
}

// ── Literal t("…") call sites must resolve ────────────────────────────────
function walk(dir, out = []) {
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) walk(p, out);
    else if (/\.(js|jsx)$/.test(ent.name)) out.push(p);
  }
  return out;
}

const refKeys = new Set(Object.keys(dicts[REFERENCE]));
const families = new Set([...allKeys].map((key) => key.split(".")[0]));
const unknown = [];
for (const file of walk(path.join(ROOT, "data"))) {
  if (file.includes(`${path.sep}locales${path.sep}`)) continue;
  const src = fs.readFileSync(file, "utf8");
  const lines = src.split("\n");
  lines.forEach((line, i) => {
    // Only literal calls: t("a.b") or t('a.b'). Dynamic ones — t("kf." + name) — cannot be
    // checked statically and are skipped rather than guessed at.
    for (const m of line.matchAll(/\bt\(\s*(["'])([^"']+)\1\s*\)/g)) {
      const key = m[2];
      if (!refKeys.has(key) && !allKeys.has(key)) {
        unknown.push(`${path.relative(ROOT, file)}:${i + 1}  t("${key}")`);
      }
    }
    // A table of keys to translate later ({ theme: "ap.theme" }): a text that
    // reads like a key, of a family that exists, and is not a file.
    for (const [, key] of line.matchAll(/["']([a-z][A-Za-z]*(?:\.[a-z][A-Za-z0-9]*)+)["']/g)) {
      if (families.has(key.split(".")[0]) && !allKeys.has(key) && !/\.(?:js|jsx|json|css|svg|html|exe)$/.test(key) && !line.includes(`t("${key}")`)) unknown.push(`${path.relative(ROOT, file)}:${i + 1}  "${key}"`);
    }
  });
}

// ── Every key is used ──────────────────────────────────────────────────────
// A key counts as used when the code spells it, or builds a text of its shape:
// `theme.${value}` and "theme." + value use every "theme.…" key.
const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const code = ["data", "scripts", "src-tauri/src"].flatMap((dir) => fs.readdirSync(path.join(ROOT, dir), { recursive: true }).map((name) => path.join(ROOT, dir, String(name))))
  .filter((file) => /\.(js|jsx|mjs|html|rs)$/.test(file) && !file.includes(`${path.sep}locales${path.sep}`))
  .map((file) => fs.readFileSync(file, "utf8")).join("\n");
const spelled = new Set([...code.matchAll(/["'`]([\w.-]+)["'`]/g)].map((m) => m[1]));
const shapes = [...code.matchAll(/`([\w.-]*\$\{[^`]*)`/g)]
  .map((m) => m[1].split(/\$\{(?:[^{}]|\{[^{}]*\})*\}/))
  .filter((parts) => parts[0].length > 1 && /^[\w.-]*\.[\w.-]*$/.test(parts.join("")))
  .map((parts) => new RegExp(`^${parts.map(escape).join("[\\w.-]+")}$`));
for (const [, prefix] of code.matchAll(/["']([\w-]+\.[\w.-]*)["']\s*\+/g)) shapes.push(new RegExp(`^${escape(prefix)}`));
// Names Rust puts together are resolved when its copy is made (bar-assets.mjs).
for (const key of Object.keys(JSON.parse(fs.readFileSync(path.join(ROOT, "src-tauri/src/bar/words.json"), "utf8")).en.text)) spelled.add(key);
const unused = [...refKeys].filter((key) => !spelled.has(key) && !shapes.some((shape) => shape.test(key)));

// ── Report ────────────────────────────────────────────────────────────────
const errors = [];
for (const [lang, keys] of Object.entries(missing)) {
  errors.push(`${lang}: ${keys.length} missing key(s)\n    ${keys.join("\n    ")}`);
}
if (unused.length) errors.push(`${unused.length} unused key(s): ${unused.join(" ")}`);
for (const u of unknown) errors.push(`unknown key: ${u}`);

console.log(`Languages: ${langs.join(", ")}  |  ${allKeys.size} keys total`);
for (const l of langs) {
  const have = Object.keys(dicts[l]).length;
  const pct = Math.round((have / allKeys.size) * 100);
  console.log(`  ${l}: ${have}/${allKeys.size} (${pct}%)`);
}

if (errors.length) {
  console.error(`\ni18n check failed:\n  - ${errors.join("\n  - ")}`);
  process.exit(1);
}
console.log("\ni18n check passed.");
