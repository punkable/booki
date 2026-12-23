/* Several windows of one app: dots under the icon, and a list nothing covers. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

test("windows are dots, numbers are notifications, and the list stays readable", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { viewport: { width: 1200, height: 500 },
    cfg: makeConfig({ pinned: [{ id: "web", kind: "app", name: "Browser", path: "C:/web.exe" }] }),
    initScript: `const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(c,a)=>c==="open_apps"?Promise.resolve({windows:[1,2,3,4].map((n)=>({hwnd:n,title:"A page with quite a long title so that it is cut in the list "+n,exe:"c:/web.exe"})),pins:{web:[1,2,3,4]}}):old(c,a);` });
  const tile = page.locator('#dock > [data-id="web"]');
  await page.waitForFunction(() => document.querySelector('[data-id="web"]').dataset.windows === "3");
  assert.equal(await tile.locator(".badge").count(), 0);
  await tile.click();
  const rows = page.locator("#ctx-menu button");
  await rows.nth(4).waitFor();
  await rows.first().hover(); await page.waitForTimeout(700);
  assert.equal(await page.evaluate(() => {
    const tip = document.querySelector(".fluent-tip.show")?.getBoundingClientRect(); const menu = document.getElementById("ctx-menu").getBoundingClientRect();
    return !!tip && tip.left < menu.right && tip.right > menu.left;
  }), false, "the hint is beside the list");
  assert.equal(await page.locator(".dock-tip.show").count(), 0, "the icon's own hint made way");
  assert.deepEqual(errors, []); await page.close();
});
