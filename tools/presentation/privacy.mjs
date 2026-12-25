/* What stays on the PC and what leaves it, in one picture, for the README:
     node tools/presentation/privacy.mjs
   docs/PRIVACY.md tells the same with every detail. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { marks } from "../../data/marks.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
const inter = readFileSync(join(root, "tools/presentation/fonts/Inter.ttf")).toString("base64");
const icon = (path) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${path}</svg>`;
const STAYS = [
  ["Your dock and its settings", '<rect x="3" y="14" width="18" height="6" rx="3"/><path d="M8 14V9M12 14V6M16 14v-4"/>'],
  ["What it learns of your habits", '<path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.6 10.8c.7.6 1 1.3 1 2.2h5.200c0-.9.300-1.600 1-2.200A6 6 0 0 0 12 3Z"/>'],
  ["Notes, tasks and reminders", '<path d="M5 4h14v11l-5 5H5ZM14 20v-5h5M8.500 9h7M8.500 13H12"/>'],
  ["Clipboard and files", '<rect x="6" y="5" width="12" height="16" rx="2"/><path d="M9 5V3h6v2"/>'],
  ["Your Assistant key, encrypted", '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>'],
];
const GOES = [
  ["Looking for updates", "and the icon of a website you pin", '<path d="M20 12a8 8 0 1 1-2.500-5.800M20 4v4h-4"/>'],
  ["The weather", "for the city you write, never where you are", '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.600 5.600 7 7M17 17l1.400 1.400M5.600 18.400 7 17M17 7l1.400-1.400"/>'],
  ["Plugins", "when you install one, each checked", '<path d="M12 4v11M7 11l5 5 5-5M5 20h14"/>'],
  ["The Assistant", "when you ask it in words, with your own plan", '<path d="M4 5h16v11H11l-4 4v-4H4Z"/>'],
];
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await browser.newPage({ viewport: { width: 1600, height: 760 } });
await page.setContent(`<style>@font-face{font-family:Inter;font-weight:100 900;src:url(data:font/ttf;base64,${inter})}
*{margin:0;box-sizing:border-box}body{width:1600px;height:760px;position:relative;overflow:hidden;font-family:Inter;color:#302f35;background:#f3e4cb;letter-spacing:-.01em}
.pond{position:absolute;inset:0 700px 0 0;background:#86b2a7}.pond:before{content:"";position:absolute;inset:0 0 auto 0;height:210px;background:#9cc3b6}
h2{font-size:44px;font-weight:700;letter-spacing:-.025em}ul{list-style:none;padding:0}li{display:flex;align-items:center;gap:20px;font-size:25px;font-weight:600}
li svg{width:34px;height:34px;flex:none}.stays{position:absolute;left:84px;top:78px}.stays ul{margin-top:44px;display:grid;gap:17px}
.stays li{background:#f8efe0;border-radius:18px;padding:17px 24px 17px 20px;width:520px}.stays li svg{color:#2f5548}
.goes{position:absolute;left:984px;top:78px}.goes ul{margin-top:44px;display:grid;gap:36px}.goes li{align-items:flex-start}.goes li svg{color:#c2663a;margin-top:2px}
small{display:block;font-size:21px;font-weight:450;color:#6b5d50;margin-top:5px}.goes p{margin-top:56px;font-size:25px;font-weight:700;color:#2f5548}
.she{position:absolute;left:640px;top:430px;width:250px}.ripple{position:absolute;left:596px;top:664px;width:340px;height:44px;border-radius:50%;background:#9cc3b6}</style>
<div class="pond"></div><i class="ripple"></i><svg class="she" viewBox="0 0 320 320">${marks.side}</svg>
<section class="stays"><h2>Stays on your PC</h2><ul>${STAYS.map(([says, path]) => `<li>${icon(path)}${says}</li>`).join("")}</ul></section>
<section class="goes"><h2>What goes out, and when</h2><ul>${GOES.map(([says, more, path]) => `<li>${icon(path)}<span>${says}<small>${more}</small></span></li>`).join("")}</ul><p>No account. No telemetry. No cloud.</p></section>`);
await page.waitForTimeout(200);
await page.screenshot({ path: join(root, "docs/presentation/privacy-en.jpg"), type: "jpeg", quality: 92 });
await browser.close();
