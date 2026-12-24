/* The capybara of Booki in its six shapes, drawn once here:
     node tools/presentation/marks.mjs [sheet.png]
   writes assets/brand/svg/marks/*.svg, and a sheet to compare them. */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const TAN = "#dfaa75", BROWN = "#b9875f", INK = "#302f35", POND = "#2f5548";
const fill = (colour, path) => `<path fill="${colour}" d="${path}"/>`;
const line = (wide, path) => `<path fill="none" stroke="${INK}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round" d="${path}"/>`;
const ear = (x, y, wide, tall, turn) => `<ellipse fill="${TAN}" cx="${x}" cy="${y}" rx="${wide}" ry="${tall}" transform="rotate(${turn} ${x} ${y})"/>`;
const bar = (y, tall) => `<rect fill="${BROWN}" x="4" y="${y}" width="312" height="${tall}" rx="${tall / 2}"/>`;

const side = [
  ear(82, 64, 30, 33, -28), ear(160, 46, 27, 29, 6),
  fill(TAN, "M16 194C16 132 50 84 100 62C158 42 222 38 262 62C282 74 296 88 304 104C312 121 316 140 316 160C316 206 288 236 248 236H232C260 258 274 286 278 314H136C66 314 16 264 16 194Z"),
  fill(BROWN, "M304 104C258 88 212 118 212 170C212 198 220 222 234 236H248C288 236 316 206 316 160C316 140 312 121 304 104Z"),
  line(12, "M138 128A28 28 0 0 1 194 128"), line(12, "M260 142L282 160L302 142M282 160C284 180 282 194 276 210"),
].join("");

export const marks = {
  // The one of always, in one piece.
  side,
  // Straight and round: the one for the smallest sizes.
  small: [
    fill(TAN, "M28 82V64A30 30 0 0 1 88 64V72H112V68A27 27 0 0 1 166 68V72H220A90 90 0 0 1 310 162V226A64 64 0 0 1 246 290H62A52 52 0 0 1 10 238V122C10 104 17 91 28 82Z"),
    fill(BROWN, "M210 290V188A60 60 0 0 1 270 128H303.3A90 90 0 0 1 310 162V226A64 64 0 0 1 246 290Z"),
    line(14, "M86 166A28 28 0 0 1 142 166"), line(14, "M242 170L264 190L286 170M264 190V240"),
  ].join(""),
  // Looking at you.
  front: [
    ear(66, 66, 31, 33, -16), ear(254, 66, 31, 33, 16),
    fill(TAN, "M16 178C16 92 74 44 160 44S304 92 304 178V234A52 52 0 0 1 252 286H68A52 52 0 0 1 16 234Z"),
    fill(BROWN, "M78 222A70 70 0 0 1 148 152H172A70 70 0 0 1 242 222V256A30 30 0 0 1 212 286H108A30 30 0 0 1 78 256Z"),
    line(12, "M38 146A13 13 0 0 1 64 146M256 146A13 13 0 0 1 282 146"), line(12, "M134 192L160 212L186 192M160 212V258"),
  ].join(""),
  // Behind the dock, as in the pond.
  dock: [
    ear(84, 90, 26, 28, -14), ear(236, 90, 26, 28, 14),
    fill(TAN, "M44 228V178C44 110 92 70 160 70S276 110 276 178V228Z"),
    fill(BROWN, "M102 228V212A58 58 0 0 1 218 212V228Z"),
    line(11, "M66 174A12 12 0 0 1 90 174M230 174A12 12 0 0 1 254 174"), line(11, "M139 186L160 202L181 186M160 202V218"),
    bar(224, 28),
  ].join(""),
  // Asleep on it.
  asleep: [
    ear(208, 90, 21, 22, 14),
    fill(TAN, "M36 226C10 186 14 88 106 86C146 86 176 96 212 96C258 97 290 112 302 142C312 172 306 206 288 226Z"),
    fill(BROWN, "M302 142C272 132 246 152 246 184C246 202 252 216 262 226H288C306 206 312 172 302 142Z"),
    line(10, "M206 142A15 15 0 0 0 236 142"), line(10, "M270 166L284 178L297 166M284 178C285 190 284 197 281 205"),
    bar(216, 42),
  ].join(""),
  // On its tile: the icon of the program.
  tile: `<clipPath id="tile"><rect width="320" height="320" rx="68"/></clipPath><g clip-path="url(#tile)"><rect width="320" height="320" fill="${POND}"/><g transform="translate(12 74) scale(.82)">${side}</g></g>`,
};
const svg = (name) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">${marks[name]}</svg>\n`;

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const folder = join(root, "assets/brand/svg/marks");
  mkdirSync(folder, { recursive: true });
  for (const name of Object.keys(marks)) writeFileSync(join(folder, `${name}.svg`), svg(name));
  if (process.argv[2]) {
    const { chromium } = await import("playwright");
    const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
    const page = await browser.newPage({ viewport: { width: 1680, height: 820 }, deviceScaleFactor: 1 });
    const word = (dark) => `<img width="230" src="data:image/svg+xml;base64,${readFileSync(join(root, `assets/brand/svg/logoonlytext${dark ? "white" : "black"}.svg`)).toString("base64")}">`;
    const at = (name, size) => `<span style="width:${size}px;height:${size}px;display:inline-block">${svg(name).replaceAll("tile\"", `t${size}${name}"`).replaceAll("#tile", `#t${size}${name}`)}</span>`;
    const row = (dark) => `<div style="background:${dark ? "#202022" : "#faf7f1"};padding:26px 30px;display:grid;grid-template-columns:repeat(6,1fr);gap:12px">${Object.keys(marks).map((name) => `<div><div>${at(name, dark ? 120 : 220)}</div><div style="display:flex;gap:12px;align-items:end;margin-top:14px">${[48, 32, 24, 20, 16].map((size) => at(name, size)).join("")}</div></div>`).join("")}</div>`;
    const lock = (dark) => `<div style="background:${dark ? "#2f5548" : "#f3e4cb"};padding:24px 40px;display:flex;gap:90px;align-items:center;flex:1"><div style="display:flex;align-items:center;gap:22px">${at("dock", 150)}<span class="w">${word(dark)}</span></div></div>`;
    await page.setContent(`<style>*{margin:0;line-height:0}svg{width:100%;height:100%}.w{width:230px;display:inline-block}</style>${row(false)}${row(true)}<div style="display:flex">${lock(false)}${lock(true)}</div>`);
    await page.screenshot({ path: process.argv[2] });
    await browser.close();
  }
}
