/* The desktops the pictures of Booki are taken on: a pond, by day and by
   night, with the capybara of the logo in it, and the same water alone.
     node tools/presentation/grounds.mjs        writes grounds/*.png */
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { marks } from "../../data/marks.js";

const here = fileURLToPath(new URL("./", import.meta.url));

const tones = {
  day: { sky: "#f3e4cb", disc: "#e67f45", far: "#cfc79f", mid: "#94a67d", near: "#4f7263", water: "#9cc3b6", deep: ["#86b2a7", "#6f9f97", "#5a8b86"], shine: "#e6eedc", reed: "#33544b", head: "#7a4a2e", fruit: "#f2b035", leaf: "#3f6a4c" },
  night: { sky: "#1f2a44", disc: "#f1dfb6", far: "#2f3f5c", mid: "#29405a", near: "#1c3145", water: "#25495c", deep: ["#1f3f52", "#193547", "#132a3a"], shine: "#7fa3a6", reed: "#0f1f2c", head: "#3b2c2a", fruit: "#d9943a", leaf: "#2d5546" },
};
const wave = (y, tall, long, shift) => {
  let path = `M-200 ${y}`;
  for (let x = -200 + shift; x < 2200; x += long) path += ` q${long / 4} ${-tall} ${long / 2} 0 t${long / 2} 0`;
  return `${path} V1200 H-200 Z`;
};
const reeds = (c, from, all) => all.map(([dx, top, lean, head]) => {
  const x = from + dx, end = x + lean;
  return `<path d="M${x} 1100 Q${x + lean * 0.1} ${(top + 1100) / 2} ${end} ${top}" stroke="${c.reed}" stroke-width="7" fill="none" stroke-linecap="round"/>${head ? `<rect x="${end - 9}" y="${top - 12}" width="18" height="${head}" rx="9" fill="${c.head}" transform="rotate(${lean / 9} ${end} ${top})"/>` : ""}`;
}).join("");
const fruit = (c, x, y, r) => `<ellipse cx="${x}" cy="${y + r * 0.55}" rx="${r * 2.1}" ry="${r * 0.42}" fill="${c.shine}" opacity=".55"/><clipPath id="f${x}"><rect x="${x - 2 * r}" y="${y - 3 * r}" width="${4 * r}" height="${3.55 * r}"/></clipPath><g clip-path="url(#f${x})"><circle cx="${x}" cy="${y}" r="${r}" fill="${c.fruit}"/><path d="M${x} ${y - r * 0.9} q${r * 0.2} ${-r * 0.8} ${r * 1.1} ${-r * 0.7} q${-r * 0.2} ${r * 0.8} ${-r * 1.1} ${r * 0.7}" fill="${c.leaf}"/></g>`;
const glints = (c, all) => all.map(([x, y, w]) => `<rect x="${x}" y="${y}" width="${w}" height="5" rx="2.5" fill="${c.shine}" opacity=".7"/>`).join("");

export function pond(tone, { alone = false, empty = false } = {}) {
  const c = tones[tone];
  const line = 706; // of the water on the capybara
  const land = alone ? `<rect width="1920" height="1080" fill="${c.water}"/>` : `
    <rect width="1920" height="1080" fill="${c.sky}"/>
    <circle cx="1450" cy="330" r="150" fill="${c.disc}"/>
    <path d="M-20 560 C200 430 420 470 640 520 S1080 560 1300 500 S1700 420 1960 520 V760 H-20Z" fill="${c.far}"/>
    <path d="M-20 600 C160 520 360 500 560 570 S900 620 1120 590 S1560 470 1960 610 V760 H-20Z" fill="${c.mid}"/>
    <path d="M-20 560 C90 560 200 590 330 622 S700 650 960 640 S1500 640 1660 600 S1850 560 1960 566 V760 H-20Z" fill="${c.near}"/>
    <path d="${wave(648, 5, 260, 0)}" fill="${c.water}"/>`;
  const water = [[alone ? 190 : 770, 12, 520, 60], [alone ? 500 : 872, 14, 640, -120], [alone ? 800 : 985, 12, 560, 40]].map(([y, t, l, s], n) => `<path d="${wave(y, t, l, s)}" fill="${c.deep[n]}"/>`).join("");
  const bather = alone || empty ? "" : `
    <clipPath id="above"><path d="M700 200 H1300 V${line} q-75 9 -150 0 t-150 0 t-150 0 t-150 0Z"/></clipPath>
    <ellipse cx="985" cy="${line + 6}" rx="262" ry="25" fill="${c.shine}" opacity=".5"/>
    <g clip-path="url(#above)"><svg x="790" y="352" width="400" height="400" viewBox="0 0 320 320">${marks.side}</svg></g>
    <path d="M768 ${line + 30} q110 22 215 14 M1010 ${line + 46} q100 0 190 -26" stroke="${c.shine}" stroke-width="5" fill="none" stroke-linecap="round" opacity=".7"/>`;
  const things = alone ? glints(c, [[140, 90, 120], [610, 130, 70], [1200, 70, 160], [1660, 240, 90], [320, 330, 90], [980, 400, 140], [1500, 610, 110], [220, 690, 150], [820, 730, 80]]) : `
    ${glints(c, [[1370, 676, 170], [1410, 694, 90], [1330, 716, 120], [420, 700, 110], [180, 742, 70], [1640, 760, 120], [560, 830, 90], [1300, 840, 150]])}
    ${fruit(c, 1296, 748, 25)}${fruit(c, 640, 762, 19)}${fruit(c, 1520, 812, 31)}
    ${reeds(c, 60, [[-30, 420, -14, 84], [10, 330, 22, 96], [48, 500, 46, 0], [70, 450, 12, 78], [104, 590, 60, 0]])}
    ${reeds(c, 1800, [[0, 610, -52, 0], [28, 470, -20, 84], [66, 380, 14, 92], [96, 540, 26, 0]])}`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">
    <filter id="paper" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".8" numOctaves="2" seed="7"/><feColorMatrix values="0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  .9 0 0 0 -.36"/></filter>
    ${land}${water}${bather}${things}<rect width="1920" height="1080" filter="url(#paper)" opacity=".16"/></svg>`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  mkdirSync(join(here, "grounds"), { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  for (const [name, art] of [["day", pond("day")], ["night", pond("night")], ["pond-day", pond("day", { empty: true })], ["pond-night", pond("night", { empty: true })], ["water-day", pond("day", { alone: true })], ["water-night", pond("night", { alone: true })]]) {
    await page.setContent(`<style>*{margin:0}svg{display:block}</style>${art}`);
    await page.screenshot({ path: join(here, "grounds", `${name}.png`) });
  }
  await browser.close();
}
