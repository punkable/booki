/* The notch is asked, it does not offer itself: it opens when the pointer
   stops on it, small first, and tells Rust whether that was wanted. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const open = async (manner = { waitMs: 250, opens: true }) => {
  const opened = await openPage(browser, port, "notch.html", { cfg: makeConfig({ notchVisibility: "always", edge: "bottom" }), viewport: { width: 356, height: 140 },
    initScript: `window.__notes=[];const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(c,a)=>{
      if(c==="notch_manner"){if(a.wanted!=null)window.__notes.push([a.situationName,a.wanted]);return Promise.resolve(${JSON.stringify(manner)});}
      if(c==="media_info")return Promise.resolve({title:"Song",artist:"Band",playing:true});
      return old(c,a);};` });
  await opened.page.mouse.move(5, 5);
  await opened.page.evaluate(() => { for (const cb of window.__listeners["booki://agent-activity"]) cb({ payload: { provider: "claude", state: "working", since: Date.now() } }); });
  return opened;
};
const size = (page) => page.evaluate(() => { const r = document.getElementById("notch-pill").getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; });
const is = (page, name) => page.evaluate((name) => document.body.classList.contains(name), name);

test("passing over it does nothing; stopping opens one line, then the rest", async () => {
  const { page, errors } = await open();
  const pill = await page.locator("#notch-pill").boundingBox();
  const y = pill.y + pill.height / 2;
  for (let x = pill.x + 2; x < pill.x + pill.width - 2; x += 12) { await page.mouse.move(x, y); await page.waitForTimeout(60); }
  assert.equal(await is(page, "card"), false, "still moving");
  await page.waitForFunction(() => document.body.classList.contains("card-small"));
  await page.waitForFunction(() => document.getElementById("notch-pill").offsetWidth === 232);
  const [, small] = await size(page);
  assert.ok(small <= 44, `${small}px`);
  await page.waitForFunction(() => document.body.classList.contains("card") && !document.body.classList.contains("card-small"));
  await page.waitForFunction(() => document.getElementById("notch-pill").offsetWidth === 336);
  assert.equal(await page.locator(".nc-chip").isVisible(), true);
  assert.deepEqual(errors, []); await page.close();
});

test("leaving at once says it was in the way; using it says it was wanted", async () => {
  const { page, errors } = await open();
  await page.locator("#notch-pill").hover();
  await page.waitForFunction(() => document.body.classList.contains("card"));
  await page.mouse.move(5, 5);
  await page.waitForFunction(() => window.__notes.length === 1);
  await page.waitForFunction(() => !document.body.classList.contains("card"));
  await page.locator("#notch-pill").hover();
  await page.waitForFunction(() => document.body.classList.contains("card") && !document.body.classList.contains("card-small"));
  await page.locator("#nc-play").click();
  await page.mouse.move(5, 5);
  await page.waitForFunction(() => window.__notes.length === 2);
  assert.deepEqual(await page.evaluate(() => window.__notes), [["desk/free", false], ["desk/free", true]]);
  assert.deepEqual(errors, []); await page.close();
});

test("where it is never wanted hovering leaves it alone, and the keyboard still opens it", async () => {
  const { page, errors } = await open({ waitMs: 200, opens: false });
  await page.locator("#notch-pill").hover();
  await page.waitForTimeout(700);
  assert.equal(await is(page, "card"), false);
  await page.keyboard.press("Tab");
  await page.waitForFunction(() => document.body.classList.contains("card"));
  assert.equal(await is(page, "card-small"), false);
  assert.deepEqual(errors, []); await page.close();
});
