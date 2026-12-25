/* Booki's faces, moving, for the README. They are the drawings of
   app/src/bar/capy.rs, filmed:
     BOOKI_CAPY_FILM=FOLDER cargo test --manifest-path app/Cargo.toml --lib filmed
     node tools/presentation/faces.mjs FOLDER       then frames.py puts them together */
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = fileURLToPath(new URL("../../", import.meta.url));
const folder = process.argv[2];
const SAYS = ["Here", "Listening", "Thinking", "Writing to you", "Preparing it", "Done", "Not sure", "Asleep"];
const inter = readFileSync(join(root, "tools/presentation/fonts/Inter.ttf")).toString("base64");
mkdirSync(join(folder, "film"), { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await browser.newPage({ viewport: { width: 1600, height: 268 } });
await page.setContent(`<style>@font-face{font-family:Inter;font-weight:100 900;src:url(data:font/ttf;base64,${inter})}
*{margin:0;box-sizing:border-box}body{width:1600px;height:268px;background:transparent}
main{width:1600px;height:268px;border-radius:28px;background:#f3e4cb;display:grid;grid-template-columns:repeat(8,1fr);padding:34px 30px 0;justify-items:center}
div{width:156px;height:156px;border-radius:50%;overflow:hidden;background:linear-gradient(#cfe0d2 58%,#86b2a7 58%)}div svg{display:block;width:156px;height:156px}
p{font:600 19px Inter;color:#302f35;text-align:center;margin-top:16px;letter-spacing:-.01em}</style><main>${SAYS.map((says) => `<section><div></div><p>${says}</p></section>`).join("")}</main>`);
await page.waitForTimeout(200);
for (let frame = 0; frame < 72; frame++) {
  const all = SAYS.map((_, nth) => readFileSync(join(folder, `${nth}-${frame}.svg`), "utf8"));
  // eslint-disable-next-line no-undef -- it runs in the page
  await page.evaluate((all) => document.querySelectorAll("div").forEach((one, nth) => { one.innerHTML = all[nth]; }), all);
  await page.screenshot({ path: join(folder, "film", `${String(frame).padStart(2, "0")}.png`), omitBackground: true });
}
await browser.close();
