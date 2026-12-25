/* Booki whole, moving, for the README: what data/rig.js knows how to do.
     node tools/presentation/moves.mjs FOLDER       then frames.py FOLDER moves puts it together */
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";
import { doing, drawn } from "../../data/rig.js";

const folder = join(process.argv[2], "film"), FPS = 20, LONG = 3.8;
const ACTS = [["hello", "#f3e4cb"], ["cool", "#e67f45"], ["dance", "#9cc3b6"], ["bath", "#2f5548"], ["thumb", "#f2b035"], ["leans", "#f3e4cb"]];
mkdirSync(folder, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await browser.newPage({ viewport: { width: 1500, height: 340 } });
for (let frame = 0; frame < FPS * LONG; frame++) {
  await page.setContent(`<style>*{margin:0}body{background:transparent}main{display:grid;grid-template-columns:repeat(${ACTS.length},1fr);width:1500px;height:340px;border-radius:28px;overflow:hidden}svg{display:block;width:100%;height:340px}</style><main>${ACTS.map(([act, ground], nth) => `<svg viewBox="-60 -110 520 707" style="background:${ground}">${drawn(doing(act, frame / FPS), `a${nth}`)}</svg>`).join("")}</main>`);
  await page.screenshot({ path: join(folder, `${String(frame).padStart(3, "0")}.png`), omitBackground: true });
}
await browser.close();
