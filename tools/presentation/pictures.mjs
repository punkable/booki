/* The pictures of the README, from what scripts/readme-windows.ps1 took of
   Booki on a real Windows (the CI run with measure "readme"):
     node tools/presentation/pictures.mjs FOLDER
     python tools/presentation/clips.py FOLDER      for what moves
   Booki itself is never drawn here: it is cut, set on its pond and framed. */
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { marks } from "../../data/marks.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
const out = join(root, "docs/presentation");
const taken = process.argv[2];
const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const places = JSON.parse(readFileSync(join(taken, "windows.json"), "utf8").replace(/^\uFEFF/, ""));
const kept = new Map();
const data = (path, kind = "png") => {
  if (!kept.has(path)) kept.set(path, `data:image/${kind};base64,${readFileSync(path).toString("base64")}`);
  return kept.get(path);
};

/* Part of a screen: [x, y, wide, tall] of it, at a size. Windows writes its
   test version over the corner of the desktop: there the ground is put back. */
const CORNER = [1688, 940, 232, 104];
function part(name, [x, y, w, h], scale, ground, style = "") {
  const at = (image, [cx, cy, cw, ch]) => `<i style="left:${(cx - x) * scale}px;top:${(cy - y) * scale}px;width:${cw * scale}px;height:${ch * scale}px;background:url(${image}) ${-cx * scale}px ${-cy * scale}px/${1920 * scale}px ${1080 * scale}px"></i>`;
  const over = ground ? at(data(join(root, "tools/presentation/grounds", `${ground}.png`)), CORNER) : "";
  return `<div class="part" style="width:${w * scale}px;height:${h * scale}px;${style}">${at(data(join(taken, `${name}.png`)), [0, 0, 1920, 1080])}${over}</div>`;
}
const placed = (html, x, y, more = "") => `<div style="position:absolute;left:${x}px;top:${y}px;${more}">${html}</div>`;
const window_ = (name, scale) => part(name, places[name], scale, null, `border-radius:${8 * scale}px;box-shadow:0 ${18 * scale}px 0 -4px #0002`);
const word = (dark) => `<img src="${data(join(root, "assets/brand/svg", `logoonlytext${dark ? "white" : "black"}.svg`), "svg+xml")}">`;

function desk() {
  const leaf = (x, top, lean) => `<path d="M${x} 742Q${x + lean * 0.2} ${(742 + top) / 2} ${x + lean} ${top}" stroke="#33544b" stroke-width="7" fill="none" stroke-linecap="round"/>`;
  const reed = (x, top, lean) => `${leaf(x, top, lean)}<rect x="${x + lean - 9}" y="${top - 10}" width="18" height="84" rx="9" fill="#7a4a2e" transform="rotate(${lean / 8} ${x + lean} ${top})"/>`;
  return `<svg viewBox="0 0 1600 1000" style="position:absolute;inset:0">
    <rect width="1600" height="1000" fill="#e9b98a"/><rect y="862" width="1600" height="138" fill="#8f5f41"/><rect y="862" width="1600" height="12" fill="#7a4e34"/>
    ${reed(1450, 420, -26)}${reed(1474, 360, 8)}${leaf(1488, 520, 46)}${leaf(1440, 560, -58)}
    <path d="M1404 700H1530L1514 850Q1512 868 1494 868H1440Q1422 868 1420 850Z" fill="#2f5548"/><path d="M1404 700H1530L1527 728H1407Z" fill="#264a3e"/>
    <path d="M690 780H910L926 846H674Z" fill="#25262b"/><rect x="600" y="842" width="400" height="28" rx="14" fill="#302f35"/>
    <rect x="206" y="66" width="1148" height="706" rx="26" fill="#302f35"/>
    <path d="M78 760H190V842Q190 868 164 868H104Q78 868 78 842Z" fill="#f7efe1"/><path d="M80 782Q40 780 42 812T82 840" fill="none" stroke="#f7efe1" stroke-width="13"/>
    <svg x="99" y="776" width="72" height="72" viewBox="0 0 320 320">${marks.front}</svg>
    <circle cx="1078" cy="840" r="30" fill="#f2b035"/><path d="M1078 812q6-22 34-20q-6 24-34 20" fill="#3f6a4c"/>
  </svg>${placed(part("group-light", [0, 0, 1920, 1080], 1100 / 1920, "day", "border-radius:6px"), 230, 90)}`;
}
const banner = (dark) => `${part(dark ? "hero-dark" : "hero-light", [0, 170, 1920, 876], 1600 / 1920, dark ? "night" : "day")}${placed(word(dark), 150, 92, "width:360px")}`;
/* For the networks: her pond as tall as it is asked for, with the dock as large
   as it is on a screen, going on out of the picture. */
const SAYS = { en: "A light dock for Windows", es: "Un dock ligero para Windows" };
const social = (lang, dark, tall) => {
  const sky = tall - 1080, ink = dark ? "#f3e4cb" : "#302f35";
  return `${placed(part(dark ? "hero-dark" : "hero-light", [206, 0, 1080, 1030], 1, dark ? "night" : "day"), 0, sky + 50)}
    ${placed(word(dark), 76, 84, "width:430px")}
    <p style="position:absolute;left:80px;top:${84 + 158}px;font:500 40px/1.25 Inter;letter-spacing:-.01em;color:${ink}">${SAYS[lang]}</p>`;
};
const looks = ["booki", "windows", "desk", "air", "ink", "candy"];
const panel = (name, x, y, scale = 1.1) => placed(part(name, places[name], scale, null, `border-radius:${18 * scale}px`), x, y);

const pictures = {
  "banner-light": [1600, 730, () => banner(false), "#f3e4cb"],
  "banner-dark": [1600, 730, () => banner(true), "#1f2a44"],
  "social-square-en": [1080, 1080, () => social("en", false, 1080), "#f3e4cb"],
  "social-square-es": [1080, 1080, () => social("es", false, 1080), "#f3e4cb"],
  "social-story-en": [1080, 1350, () => social("en", true, 1350), "#1f2a44"],
  "social-story-es": [1080, 1350, () => social("es", true, 1350), "#1f2a44"],
  "hero-en": [1600, 1000, desk, "#e9b98a"],
  // The same dock, the sun on one side and the moon on the other.
  "dark-en": [1600, 640, () => `${part("hero-light", [160, 400, 1600, 640], 1, "day")}${placed(part("hero-dark", [160, 400, 1600, 640], 1, "night"), 0, 0, "clip-path:polygon(870px 0,100% 0,100% 100%,730px 100%)")}`, "#1f2a44"],
  "settings-en": [1600, 1080, () => `${placed(window_("home-light", 0.98), 64, 60)}${placed(window_("appearance-dark", 0.98), 576, 236)}`, "#6f9f97"],
  "looks-en": [1600, 960, () => looks.map((name, n) => placed(part(`look-${name}`, [210, 884, 1500, 150], 1600 / 1500, "day"), 0, n * 160)).join(""), "#6f9f97"],
  "groups-en": [1600, 760, () => `${part("group-light", [190, 420, 800, 610], 1.246, "day")}${placed(part("gallery-dark", [250, 420, 642, 610], 1.246, "night"), 800, 0)}`, "#1f2a44"],
  "widgets-en": [1600, 936, () => `<img src="${data(join(root, "tools/presentation/grounds/water-day.png"))}" style="position:absolute;inset:0;width:100%;height:100%;object-fit:cover">${panel("weather-light", 48, 70)}${panel("system-dark", 432, 190)}${panel("launcher-dark", 48, 706)}${panel("focus-light", 816, 70)}${panel("devices-light", 1200, 130)}${panel("notes-dark", 1200, 448)}`, "#6f9f97"],
};

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
for (const [name, [width, height, make, ground]] of Object.entries(pictures)) {
  if (process.argv[3] && !process.argv[3].split(",").includes(name)) continue;
  const page = await browser.newPage({ viewport: { width, height } });
  await page.setContent(`<style>@font-face{font-family:Inter;font-weight:100 900;src:url(${data(join(root, "tools/presentation/fonts/Inter.ttf"), "ttf").replace("image/ttf", "font/ttf")})}*{margin:0;box-sizing:border-box}body{background:${ground};position:relative;overflow:hidden;width:${width}px;height:${height}px}.part{position:relative;overflow:hidden;flex:none}.part i{position:absolute}img,svg{display:block;width:100%}</style>${make()}`);
  await page.waitForTimeout(150);
  await page.screenshot({ path: join(out, `${name}.jpg`), type: "jpeg", quality: 90 });
  await page.close();
}
await browser.close();
const files = {};
for (const name of [...Object.keys(pictures), "island-en"]) files[`docs/presentation/${name}.jpg`] = createHash("sha256").update(readFileSync(join(out, `${name}.jpg`))).digest("hex");
writeFileSync(join(out, "release-captures.json"), `${JSON.stringify({ version, edition: "official", kind: "Booki on a real Windows, with made-up notes, tasks and readings", files }, null, 2)}\n`);
console.log(`${Object.keys(files).length} pictures for ${version}`);
