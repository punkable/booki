/* The launch video: twenty seconds of Booki, from what readme-windows.ps1 -Film
   took of it on a real Windows.
     node tools/presentation/launch.mjs FOLDER OUT [wide|tall] [from to]
   FOLDER has shots/<scene>/00001.jpg… at 60 a second, and marks.json with when
   each thing happens in them. OUT gets one picture for each frame. */
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium } from "playwright";
import { marks, TAN, BROWN, INK } from "../../data/marks.js";
import { pond } from "./grounds.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const [, , folder, out, shape = "wide", from = "0", to = "1200"] = process.argv;
const tall = shape === "tall";
const [W, H] = tall ? [1080, 1350] : [1920, 1080];
const file = (path) => pathToFileURL(join(root, path)).href;
const when = JSON.parse(readFileSync(join(folder, "marks.json"), "utf8"));
/* Her pond without her: she is drawn apart, and lives. */
const bare = (tone) => pond(tone).replace(/<clipPath id="above">[\s\S]*?<\/g>/, "").replace(/<ellipse cx="985"[^>]*>/, "").replace(/<path d="M768 736[^>]*>/, "");
/* All of her, to be moved: in the page she is RIG.drawn and RIG.doing. */
const rig = readFileSync(join(root, "data/rig.js"), "utf8").replace(/^import .*$/m, `const TAN=${JSON.stringify(TAN)},BROWN=${JSON.stringify(BROWN)},INK=${JSON.stringify(INK)};`).replace(/^export /gm, "");
const glyphs = JSON.parse(readFileSync(join(root, "app/src/bar/glyphs.json"), "utf8"));
const html = `<meta charset="utf8"><style>
@font-face{font-family:Inter;font-weight:100 900;src:url(${file("tools/presentation/fonts/Inter.ttf")})}
*{margin:0;box-sizing:border-box}body{width:${W}px;height:${H}px;overflow:hidden;background:#f3e4cb;font-family:Inter;color:#302f35}
.all{position:absolute;inset:0;overflow:hidden}.world{position:absolute;left:0;top:0;width:1920px;height:1080px;transform-origin:0 0}
.world svg.pond,.world>svg{position:absolute;inset:0}img.shot{position:absolute;inset:0;width:1920px;height:1080px}
h1{position:absolute;font-weight:750;letter-spacing:-.035em;line-height:1.02;white-space:nowrap}h1 b{font-weight:750;display:inline-block}
.patch{position:absolute;left:1688px;top:940px;width:232px;height:104px}
.sign{position:absolute;border-radius:999px}.sign h1{position:static}
.tag{position:absolute;border-radius:999px;font-weight:650;letter-spacing:-.01em}
</style><body><div class="all" id="a"></div><script>
const W=${W},H=${H},TALL=${tall},MARKS=${JSON.stringify(when)};
const clamp=(v,a=0,b=1)=>Math.min(b,Math.max(a,v)),lin=(t,a,b)=>clamp((t-a)/(b-a)),ease=u=>u<.5?4*u*u*u:1-Math.pow(-2*u+2,3)/2,out3=u=>1-Math.pow(1-u,3),back=u=>{const c=1.6;return 1+(c+1)*Math.pow(u-1,3)+c*Math.pow(u-1,2)};
const mix=(a,b,u)=>a+(b-a)*u;
const el=(html)=>{const d=document.createElement("div");d.innerHTML=html.trim();return d.firstChild};
const a=document.getElementById("a");
/* A camera on a desktop of 1920x1080: what is in the middle, and how near. */
const look=(world,x,y,z)=>{const w=W/2/z,h=H/2/z;x=clamp(x,w,1920-w);y=clamp(y,h,1080-h);world.style.transform="translate("+(W/2-x*z)+"px,"+(H/2-y*z)+"px) scale("+z+")"};
const scene=(name)=>{const s=el('<div class="all" style="visibility:hidden"><div class="world"><img class="shot"><div class="patch"></div></div></div>');a.append(s);s.shot=s.querySelector("img");s.world=s.querySelector(".world");s.name=name;return s};
const words=(s,size,style="")=>{const h=el("<h1 style='font-size:"+size+"px;"+style+"'>"+s.split(" ").map(w=>"<b>"+w+"</b>").join(" ")+"</h1>");return h};
/* Words come up one after another, each when it is said. */
const say=(h,t,at,gone)=>{[...h.children].forEach((b,n)=>{const u=lin(t,at[Math.min(n,at.length-1)]-.06,at[Math.min(n,at.length-1)]+.26);b.style.opacity=clamp(u*2.4);b.style.transform="translateY("+(1-back(u))*34+"px) rotate("+(1-out3(u))*3+"deg)"});const g=lin(t,gone,gone+.22);h.style.opacity=1-g;h.style.translate="0 "+(-22*ease(g))+"px"};
</script>`;
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await browser.newPage({ viewport: { width: W, height: H } });
page.on("pageerror", (error) => { console.error(String(error)); process.exit(1); });
mkdirSync(join(folder, "page"), { recursive: true });
const { writeFileSync } = await import("node:fs");
const where = join(folder, "page", `${shape}-${from}.html`);
writeFileSync(where, html);
for (const tone of ["day", "night"]) {
  const still = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  await still.setContent(`<style>*{margin:0}svg{display:block}</style>${bare(tone)}`);
  await still.screenshot({ path: join(folder, "page", `bare-${tone}-${shape}-${from}.png`) });
  await still.close();
}
await page.goto(pathToFileURL(where).href);
await page.evaluate(readFileSync(join(root, "tools/presentation/launch-scenes.js"), "utf8").replace("/*ART*/", () => `const RIG=(()=>{${rig};return{rest,poses,blend,drawn,doing}})();const ART=${JSON.stringify({ bare: Object.fromEntries(["day", "night"].map((tone) => [tone, pathToFileURL(join(folder, "page", `bare-${tone}-${shape}-${from}.png`)).href])), side: marks.side, dock: marks.dock, glyphs, logo: file("docs/brand/png/logo.png"), day: file("tools/presentation/grounds/day.png"), night: file("tools/presentation/grounds/night.png"), mock: ["poster", "stickers", "pin", "mug"].map((name) => file(`docs/brand/mockups/${name}.jpg`)), shots: pathToFileURL(join(folder, "shots")).href })};`));
await page.evaluate(() => document.fonts.ready);
mkdirSync(out, { recursive: true });
for (let frame = Number(from); frame < Number(to); frame++) {
  await page.evaluate((t) => window.seek(t), frame / 60);
  await page.screenshot({ path: join(out, `${String(frame).padStart(5, "0")}.jpg`), type: "jpeg", quality: 95 });
}
await browser.close();
