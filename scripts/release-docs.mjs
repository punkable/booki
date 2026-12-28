/* Keep the public release entry points synchronized; no publishing or network. */
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { currentRelease, previousReleases } from "../data/release-notes.js";
import { setLang } from "../data/i18n.js";

export const root = fileURLToPath(new URL("../", import.meta.url));
export const version = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
export const hash = (path) => createHash("sha256").update(readFileSync(join(root, path))).digest("hex");
const regions = (language, { preview = false } = {}) => {
  const es = language === "es";
  setLang(language);
  const release = currentRelease();
  if (release.version !== version) throw new Error("The in-app changelog version differs from package.json; update data/release-notes.js first.");
  const base = `https://github.com/punkable/booki/releases/download/v${version}/Booki_${version}`;
  const history = previousReleases().slice(0, 3).map((entry) => `| [${entry.version}](docs/releases/v${entry.version}.md) | ${entry.headline} |`).join("\n");
  return {
    history: `## ${es ? "Actualizaciones recientes" : "Recent updates"}\n\n| ${es ? "Versión" : "Version"} | ${es ? "Qué cambió" : "What changed"} |\n|---|---|\n${history}\n\n[${es ? "Todas las versiones publicadas" : "All published releases"}](https://github.com/punkable/booki/releases)`,
    news: `## ${es ? "Novedades de" : "What's new in"} ${version}\n\n${release.headline}\n\n${release.sections.flatMap((section) => section.notes.map((note) => `- ${note}`)).join("\n")}\n\n[${es ? "Notas completas" : "Full release notes"}](docs/releases/v${version}.md)`,
    download: `<p align="center">\n  <a href="${base}_x64-setup.exe"><b>${es ? "Descargar para Windows" : "Download for Windows"} v${version} (x64)</b></a> ·\n  <a href="${base}_arm64-setup.exe">ARM64</a> ·\n  <a href="docs/releases/v${version}.md">${es ? "Novedades" : "What's new"} v${version}</a>\n</p>`,
    media: preview
      ? `<p align="center"><sub>${es ? `Vista previa de esta rama, basada en v${version}, con iconos y datos de ejemplo. Incluye cambios aún no publicados; las descargas corresponden a la versión estable.` : `Branch preview based on v${version}, with example icons and data. Includes unpublished changes; downloads point to the stable release.`}</sub></p>`
      : `<p align="center"><sub>${es ? `Fotos de Booki v${version} en Windows, con notas, tareas y lecturas de ejemplo.` : `Photographs of Booki v${version} on Windows, with made-up notes, tasks and readings.`}</sub></p>`,
  };
};
function region(name, body) { return `<!-- booki:${name}:start -->\n${body}\n<!-- booki:${name}:end -->`; }
const captions = {
  en: {"hero": "The Booki dock on Windows with apps, a group, a folder, clock, weather, system, music, devices, a note and a focus timer", "island": "The Booki notch over a night pond: at rest with a timer, in one line, and open with the timer and OpenCode at work", "groups": "A Booki group open over the dock, and a folder of photos open as a gallery", "widgets": "Four Booki panels open from the dock: system, notes, devices, and focus with tasks", "settings": "Booki Settings: Home and Appearance", "dark": "The Booki dock in dark mode, alone and with a group open"},
};
export function syncReadmes(options = {}) {
  for (const language of ["en"]) {
    const path = join(root, language === "es" ? "README.es.md" : "README.md");
    let text = readFileSync(path, "utf8");
    for (const [name, body] of Object.entries(regions(language, options))) {
      const pattern = new RegExp(`<!-- booki:${name}:start -->[\\s\\S]*?<!-- booki:${name}:end -->`);
      if (!pattern.test(text)) throw new Error(`Missing managed ${name} region in ${path}`);
      text = text.replace(pattern, () => region(name, body));
    }
    for (const [name, caption] of Object.entries(captions[language])) {
      const pattern = new RegExp(`(<img src="docs/presentation/${name}-${language}\\.jpg"[^>]*alt=")[^"]*"`);
      text = text.replace(pattern, (_, prefix) => `${prefix}${caption}"`);
    }
    writeFileSync(path, text);
  }
}
export function checkReleaseDocs() {
  const notes = `docs/releases/v${version}.md`;
  if (!existsSync(join(root, notes)) || !readFileSync(join(root, notes), "utf8").startsWith(`# Booki ${version}`)) throw new Error(`Missing versioned release notes: ${notes}`);
  for (const language of ["en"]) {
    const path = language === "es" ? "README.es.md" : "README.md";
    const text = readFileSync(join(root, path), "utf8");
    for (const [name, body] of Object.entries(regions(language))) {
      if (!text.includes(region(name, body))) throw new Error(`Stale ${name} in ${path}; run npm run release:prepare`);
    }
    for (const name of ["hero", "island", "groups", "widgets", "settings", "dark"]) {
      if (!text.includes(`docs/presentation/${name}-${language}.jpg`)) throw new Error(`Missing ${name} screenshot in ${path}`);
      if (!text.includes(`alt="${captions[language][name]}"`)) throw new Error(`Stale screenshot caption: ${name}/${language}`);
    }
  }
  const manifest = JSON.parse(readFileSync(join(root, "docs/presentation/release-captures.json"), "utf8"));
  validateCaptures(manifest, { version, hash });
  console.log(`Release documentation, download buttons and ${Object.keys(manifest.files).length} screenshots match ${version}.`);
}
export function validateCaptures(manifest, expected) {
  if (manifest.version !== expected.version || manifest.edition !== "official") throw new Error("Screenshots do not match this version; run npm run release:prepare");
  for (const [file, digest] of Object.entries(manifest.files ?? {})) {
    if (!/^docs\/presentation\/[\w-]+\.(jpg|webp|png)$/.test(file) || digest !== expected.hash(file)) throw new Error("Unverified screenshot: " + file);
  }
  for (const language of ["en"]) for (const name of ["hero", "island", "groups", "widgets", "settings", "dark"]) {
    const path = `docs/presentation/${name}-${language}.jpg`;
    if (!manifest.files?.[path] || manifest.files[path] !== expected.hash(path)) throw new Error(`Unverified screenshot: ${path}`);
  }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  if (process.argv.includes("--sync")) syncReadmes({ preview: process.argv.includes("--preview") });
  else checkReleaseDocs();
}
