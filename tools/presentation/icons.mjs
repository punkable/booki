/* The icons the dock of the pictures and the film wears: own pictures, as
   anybody can give their apps in Settings, in the colours of Booki's pond.
     node tools/presentation/icons.mjs [SHEET.png]        writes icons/*.png */
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const here = fileURLToPath(new URL("./", import.meta.url));
const CREAM = "#fbf1dc", INK = "#302f35", SUN = "#e67f45", GOLD = "#f2b035", LEAF = "#3f6a4c";
const line = (d, colour = CREAM, wide = 16) => `<path d="${d}" fill="none" stroke="${colour}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round"/>`;
/* [from, to] of what is behind, and what is drawn on it, on a square of 256. */
export const icons = {
  browser: [["#8fc4b7", "#3f7f78"], `<circle cx="128" cy="128" r="74" fill="${CREAM}"/><path d="M168 88 L142 142 L114 114Z" fill="${SUN}"/><path d="M88 168 L114 114 L142 142Z" fill="#4f7263"/><circle cx="128" cy="128" r="9" fill="${CREAM}"/>`],
  mail: [["#f5a86f", "#d9632e"], `<rect x="52" y="76" width="152" height="108" rx="20" fill="${CREAM}"/>${line("M66 94 L128 142 L190 94", "#d9632e", 13)}`],
  music: [["#c98bb0", "#7d4470"], `<path d="M104 78 L184 62 V160 a24 20 0 1 1 -18 -19 V98 L122 107 V176 a24 20 0 1 1 -18 -19Z" fill="${CREAM}"/>`],
  photos: [["#fdf3df", "#f0dcb6"], `<clipPath id="p"><rect x="44" y="56" width="168" height="144" rx="26"/></clipPath><g clip-path="url(#p)"><rect x="40" y="50" width="180" height="160" fill="#f7e3bf"/><circle cx="162" cy="104" r="24" fill="${SUN}"/><path d="M40 158 Q84 104 128 142 T220 130 V210 H40Z" fill="#94a67d"/><path d="M40 176 Q90 156 130 172 T220 164 V210 H40Z" fill="#5f9b91"/></g>`],
  notes: [["#f9cc62", "#e39a1c"], `<path d="M76 54 H180 a18 18 0 0 1 18 18 V160 L160 202 H76 a18 18 0 0 1 -18 -18 V72 a18 18 0 0 1 18 -18Z" fill="${CREAM}"/><path d="M198 160 H176 a16 16 0 0 0 -16 16 V202Z" fill="#e9cf9a"/>${line("M88 96 H168 M88 126 H168 M88 156 H132", "#d08a12", 11)}`],
  calendar: [["#fffaf0", "#eedfc0"], `<path d="M0 0 H256 V84 H0Z" fill="${SUN}"/><circle cx="82" cy="42" r="10" fill="${CREAM}"/><circle cx="174" cy="42" r="10" fill="${CREAM}"/><text x="128" y="204" text-anchor="middle" font-family="Inter" font-size="112" font-weight="750" letter-spacing="-6" fill="${INK}">25</text>`],
  code: [["#4a5a72", "#1f2a44"], `${line("M92 92 L56 128 L92 164 M164 92 L200 128 L164 164", CREAM, 17)}${line("M142 78 L114 178", GOLD, 17)}`],
  chat: [["#a9ba8c", "#5d7f55"], `<path d="M74 66 H182 a28 28 0 0 1 28 28 V140 a28 28 0 0 1 -28 28 H128 L90 202 V168 H74 a28 28 0 0 1 -28 -28 V94 a28 28 0 0 1 28 -28Z" fill="${CREAM}"/><circle cx="92" cy="118" r="11" fill="#5d7f55"/><circle cx="128" cy="118" r="11" fill="#5d7f55"/><circle cx="164" cy="118" r="11" fill="#5d7f55"/>`],
  maps: [["#dfe6cb", "#a7bf96"], `<path d="M0 168 Q70 128 120 172 T256 152 V256 H0Z" fill="#7fb3aa"/>${line("M46 210 Q92 150 128 166 T214 96", CREAM, 15)}<path d="M168 44 a40 40 0 0 1 40 40 C208 116 168 148 168 148 S128 116 128 84 a40 40 0 0 1 40 -40Z" fill="${SUN}"/><circle cx="168" cy="84" r="15" fill="${CREAM}"/>`],
  video: [["#d8745a", "#96392f"], `<rect x="48" y="66" width="160" height="124" rx="26" fill="${CREAM}"/><path d="M112 98 L158 128 L112 158Z" fill="#b8493a" stroke="#b8493a" stroke-width="10" stroke-linejoin="round"/>`],
  paint: [["#b9a3d0", "#6d5596"], `<path d="M128 50 C76 50 44 86 44 130 C44 176 82 206 124 206 C146 206 144 186 138 176 C130 160 142 148 158 148 H182 C202 148 212 134 212 118 C212 78 174 50 128 50Z" fill="${CREAM}"/><circle cx="88" cy="112" r="14" fill="${SUN}"/><circle cx="124" cy="86" r="14" fill="${GOLD}"/><circle cx="166" cy="100" r="14" fill="#5f9b91"/><circle cx="84" cy="152" r="14" fill="#7d4470"/>`],
  books: [["#7fa9b8", "#33607a"], `<path d="M128 84 C108 64 78 62 50 68 V182 C78 176 108 178 128 198 C148 178 178 176 206 182 V68 C178 62 148 64 128 84Z" fill="${CREAM}"/>${line("M128 86 V192", "#33607a", 9)}`],
  games: [["#6fa08f", "#2f5d50"], `<path d="M84 84 H172 C206 84 220 150 212 176 C204 202 176 192 162 168 H94 C80 192 52 202 44 176 C36 150 50 84 84 84Z" fill="${CREAM}"/>${line("M90 112 V144 M74 128 H106", "#2f5d50", 13)}<circle cx="158" cy="138" r="10" fill="${SUN}"/><circle cx="182" cy="114" r="10" fill="${GOLD}"/>`],
  store: [["#f3c077", "#cf8430"], `<path d="M66 94 H190 L200 192 a14 14 0 0 1 -14 16 H70 a14 14 0 0 1 -14 -16Z" fill="${CREAM}"/>${line("M96 116 V84 a32 32 0 0 1 64 0 V116", "#a8621c", 13)}`],
  camera: [["#8c8791", "#46434d"], `<path d="M54 92 H88 L104 68 H152 L168 92 H202 a16 16 0 0 1 16 16 V176 a16 16 0 0 1 -16 16 H54 a16 16 0 0 1 -16 -16 V108 a16 16 0 0 1 16 -16Z" fill="${CREAM}"/><circle cx="128" cy="138" r="34" fill="#46434d"/><circle cx="128" cy="138" r="19" fill="#7fb3aa"/><circle cx="190" cy="114" r="7" fill="${SUN}"/>`],
  folder: [null, `<path d="M26 70 a22 22 0 0 1 22 -22 H96 a22 22 0 0 1 16 7 L126 70 H208 a22 22 0 0 1 22 22 V188 a22 22 0 0 1 -22 22 H48 a22 22 0 0 1 -22 -22Z" fill="#4f8078"/><rect x="50" y="66" width="156" height="96" rx="14" fill="${CREAM}"/><circle cx="168" cy="96" r="17" fill="${SUN}"/><path d="M26 112 H230 V190 a22 22 0 0 1 -22 22 H48 a22 22 0 0 1 -22 -22Z" fill="url(#g)"/>`, ["#8fc4b7", "#5b968c"]],
};
/* A square with the round corners of a dock, lit from above. */
export const drawn = (name) => {
  const [behind, art, own] = icons[name], [from, to] = behind ?? own, id = `s${name}`;
  const shape = `<clipPath id="${id}"><path d="M128 8 C214 8 248 42 248 128 S214 248 128 248 S8 214 8 128 S42 8 128 8Z"/></clipPath>`;
  const inside = art.replaceAll("#p)", `#${id}p)`).replace('id="p"', `id="${id}p"`).replaceAll("#g)", `#${id}g)`);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><linearGradient id="${id}g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient>${behind
    ? `${shape}<g clip-path="url(#${id})"><rect width="256" height="256" fill="url(#${id}g)"/>${inside}</g><path d="M128 10 C213 10 246 43 246 128 S213 246 128 246 S10 213 10 128 S43 10 128 10Z" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="4"/>` : inside}</svg>`;
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  mkdirSync(join(here, "icons"), { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
  const page = await browser.newPage({ viewport: { width: 256, height: 256 } });
  const font = `@font-face{font-family:Inter;font-weight:100 900;src:url(data:font/ttf;base64,${(await import("node:fs")).readFileSync(join(here, "fonts/Inter.ttf")).toString("base64")})}`;
  for (const name of Object.keys(icons)) {
    await page.setContent(`<style>${font}*{margin:0}svg{display:block}</style>${drawn(name)}`);
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: join(here, "icons", `${name}.png`), omitBackground: true });
  }
  if (process.argv[2]) {
    await page.setViewportSize({ width: 1240, height: 330 });
    await page.setContent(`<style>${font}*{margin:0}body{background:#6f9f97;padding:24px;display:flex;flex-wrap:wrap;gap:14px}svg{width:128px;height:128px}</style>${Object.keys(icons).map(drawn).join("")}`);
    await page.screenshot({ path: process.argv[2] });
  }
  await browser.close();
}
