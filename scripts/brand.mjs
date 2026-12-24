/* Everything that carries the mark, made from data/marks.js:
     node scripts/brand.mjs [sheet.png]
   the icons of the program and of the bar's tray, the pictures of the
   installer, assets/brand and docs/brand/png; and a sheet to look at. */
/* global document, Image */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { marks, pond, tile, INK, TAN } from "../data/marks.js";

const root = fileURLToPath(new URL("../", import.meta.url));
const svg = (inside, box = "0 0 320 320", size = "") => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}"${size}>${inside}</svg>`;
const put = (path, data) => { mkdirSync(join(root, path, ".."), { recursive: true }); writeFileSync(join(root, path), data); };

// The word, as it always was, with its colours in place.
const letters = readFileSync(join(root, "assets/brand/svg/logoonlytextblack.svg"), "utf8").match(/<path[^>]*>/g).join("")
  .replace(/class="cls-(\d)"/g, (_, n) => `fill="${n === "1" ? "INK" : TAN}"`);
const logo = (ink) => svg(`<g transform="translate(0 -53) scale(.94)">${marks.dock}</g><g transform="translate(330 7) scale(.75)">${letters.replaceAll("INK", ink)}</g>`, "0 0 910 190");
const art = {
  ...Object.fromEntries(Object.entries(marks).map(([name, inside]) => [`marks/${name}`, svg(inside)])),
  "marks/tile": svg(tile()), isotype: svg(marks.side), logo: logo(INK), logowhite: logo("#ffffff"), isotypewhite: svg(marks.side),
  "isotype-dev": svg(marks.small),
};
for (const [name, text] of Object.entries(art)) put(`assets/brand/svg/${name}.svg`, `${text}\n`);

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await browser.newPage();
async function shot(html, width, height) {
  await page.setViewportSize({ width, height });
  await page.setContent(`<style>*{margin:0}body{width:${width}px;height:${height}px;overflow:hidden;position:relative}svg{display:block}</style>${html}`);
  return page.screenshot({ omitBackground: true, type: "png" });
}
const sized = (text, w, h = w) => text.replace("<svg ", `<svg width="${w}" height="${h}" `);

function ico(images) {
  const head = Buffer.alloc(6 + images.length * 16);
  head.writeUInt16LE(1, 2); head.writeUInt16LE(images.length, 4);
  let from = head.length;
  images.forEach(({ size, data }, n) => {
    const at = 6 + n * 16;
    head.writeUInt8(size % 256, at); head.writeUInt8(size % 256, at + 1);
    head.writeUInt16LE(1, at + 4); head.writeUInt16LE(32, at + 6); head.writeUInt32LE(data.length, at + 8); head.writeUInt32LE(from, at + 12);
    from += data.length;
  });
  return Buffer.concat([head, ...images.map((one) => one.data)]);
}
for (const [folder, ground] of [["app/icons", undefined], ["app/icons-dev", "#2b62a8"]]) {
  const icon = [], tray = [];
  for (const size of [16, 20, 24, 32, 40, 48, 64, 128, 256]) icon.push({ size, data: await shot(sized(svg(tile(size, ground)), size), size, size) });
  // On the taskbar, light or dark, she is alone.
  for (const size of [16, 20, 24, 32, 40, 48]) tray.push({ size, data: await shot(sized(svg(marks.small, "0 22 320 280").replace("<svg ", '<svg preserveAspectRatio="xMidYMid" '), size), size, size) });
  put(`${folder}/icon.ico`, ico(icon)); put(`${folder}/tray.ico`, ico(tray)); put(`${folder}/icon.png`, icon.at(-1).data);
}

// NSIS wants bitmaps of 24 bits, their rows from the lowest up.
async function bitmap(path, html, w, h) {
  const png = await shot(html, w, h);
  const rgba = await page.evaluate(async ({ url, w, h }) => {
    const image = new Image(); image.src = url; await image.decode();
    const on = Object.assign(document.createElement("canvas"), { width: w, height: h }).getContext("2d");
    on.drawImage(image, 0, 0); return Array.from(on.getImageData(0, 0, w, h).data);
  }, { url: `data:image/png;base64,${png.toString("base64")}`, w, h });
  const row = (w * 3 + 3) & ~3, file = Buffer.alloc(54 + row * h);
  file.write("BM");
  for (const [at, value] of [[2, file.length], [10, 54], [14, 40], [18, w], [22, h], [34, row * h]]) file.writeUInt32LE(value, at);
  file.writeUInt16LE(1, 26); file.writeUInt16LE(24, 28);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) for (let c = 0; c < 3; c++) file[54 + (h - 1 - y) * row + x * 3 + c] = rgba[(y * w + x) * 4 + 2 - c];
  put(path, file); return png;
}
const tall = `<div style="background:#f3e4cb;position:absolute;inset:0"></div><div style="position:absolute;left:-426px;bottom:0">${sized(svg(pond(false), "1600 0 640 200"), 736, 230)}</div><div style="position:absolute;left:0;right:0;bottom:0;height:0"></div><div style="position:absolute;left:32px;top:34px">${sized(svg(letters.replaceAll("INK", INK), "0 0 768.06 234.18"), 100, 31)}</div>`;
const side = await bitmap("app/installer/sidebar.bmp", tall, 164, 314);
const head = await bitmap("app/installer/header.bmp", `<div style="background:#fff;position:absolute;inset:0"></div><div style="position:absolute;left:14px;top:15px">${sized(logo(INK), 122, 26)}</div>`, 150, 57);
for (const [name, text, w, h] of [["isotype", art.isotype, 1024, 1024], ["isotypewhite", art.isotype, 1024, 1024], ["logo", art.logo, 1820, 380], ["logowhite", art.logowhite, 1820, 380], ["tile", svg(tile()), 1024, 1024]]) put(`docs/brand/png/${name}.png`, await shot(sized(text, w, h), w, h));

// Side by side, for the README: on any page, light or dark.
put("docs/brand/png/shapes.png", await shot(`<div style="background:#f3e4cb;position:absolute;inset:0;display:flex;align-items:center;justify-content:space-around;padding:0 40px">${[...Object.values(marks), tile()].map((one) => sized(svg(one), 200)).join("")}</div>`, 1600, 290));
// All of her shapes together.
put("docs/brand/png/marks.png", await shot(`<div style="background:#faf7f1;position:absolute;inset:0;display:grid;grid-template-columns:repeat(3,1fr);place-items:center">${[...Object.values(marks), tile()].map((one) => sized(svg(one), 400)).join("")}</div>`, 1536, 1024));

if (process.argv[2]) {
  let n = 0;
  const at = (text, w, h = w) => { n += 1; return `<span style="display:inline-block;margin:0 9px 9px 0">${sized(text, w, h).replaceAll("tile\"", `t${n}"`).replaceAll("#tile", `#t${n}`)}</span>`; };
  const row = (dark) => `<div style="background:${dark ? "#202022" : "#faf7f1"};padding:22px 26px">${Object.values(marks).map((one) => at(svg(one), 130)).join("")}${at(svg(tile()), 130)}<br>${[256, 48, 40, 32, 24, 20, 16].map((size) => at(svg(tile(size)), size === 256 ? 96 : size)).join("")}${[48, 32, 24, 20, 16].map((size) => at(svg(marks.small), size)).join("")}${at(dark ? art.logowhite : art.logo, 300, 63)}</div>`;
  const picture = (png) => `<img src="data:image/png;base64,${png.toString("base64")}" style="margin:14px">`;
  await page.setViewportSize({ width: 1180, height: 1000 });
  await page.setContent(`<style>*{margin:0}svg{display:block}</style>${row(false)}${row(true)}<div style="display:flex;background:#ddd">${picture(side)}<div>${picture(head)}<br>${at(svg(pond(false), "1600 0 640 200"), 480, 150)}${at(svg(pond(true), "1600 0 640 200"), 480, 150)}</div></div>`);
  await page.screenshot({ path: process.argv[2] });
}
await browser.close();
