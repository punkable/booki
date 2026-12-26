import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const tag = `v${version}`;
const output = join("dist", "release-assets");
mkdirSync(output, { recursive: true });
const platforms = {};
for (const [target, arch, platform] of [
  ["x86_64-pc-windows-msvc", "x64", "windows-x86_64"],
  ["aarch64-pc-windows-msvc", "arm64", "windows-aarch64"],
]) {
  const dir = join("app", "target", target, "release", "bundle", "nsis");
  if (!existsSync(dir)) throw new Error(`Missing ${dir}.`);
  const installer = readdirSync(dir).find((name) => name === `Booki_${version}_${arch}-setup.exe`);
  if (!installer) throw new Error(`Missing signed ${arch} NSIS installer.`);
  const signatureFile = join(dir, `${installer}.sig`);
  if (!existsSync(signatureFile)) throw new Error(`Missing ${signatureFile}.`);
  const signature = readFileSync(signatureFile, "utf8").trim();
  if (!signature) throw new Error(`Empty ${signatureFile}.`);
  copyFileSync(join(dir, installer), join(output, installer));
  copyFileSync(signatureFile, join(output, `${installer}.sig`));
  platforms[platform] = { signature, url: `https://github.com/punkable/booki/releases/download/${tag}/${installer}`, size: statSync(join(dir, installer)).size };
}
const notesPath = join("docs", "releases", `${tag}.md`);
const notes = existsSync(notesPath) ? readFileSync(notesPath, "utf8").trim() : "";
// The same in each language, for a Booki that asks before it downloads anything.
const newsPath = join("app", "src", "bar", "news.json");
const all = existsSync(newsPath) ? JSON.parse(readFileSync(newsPath, "utf8")) : {};
const news = {};
for (const [lang, releases] of Object.entries(all)) {
  const one = releases.find((release) => release.version === version);
  if (!one?.gains?.length) throw new Error(`${newsPath} does not say in ${lang} what ${version} brings.`);
  news[lang] = { headline: one.headline, gains: one.gains, sections: one.sections.map(([, title, notes]) => [title, notes]) };
}
writeFileSync(join(output, "latest.json"), `${JSON.stringify({ version, notes, news, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`);
console.log(`Prepared ${tag} with x64 and arm64 installers.`);
