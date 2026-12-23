/* An open folder: the view that suits what it holds, dates, and what it keeps. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { dateText, sizeText, whenOf } from "../src/dock/folder-text.js";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const open = (path, summary) => openPage(browser, port, "index.html", { viewport: { width: 1200, height: 760 },
  cfg: makeConfig({ pinned: [{ id: "f", kind: "folder", name: "Things", path }] }),
  initScript: `const old=window.__TAURI__.core.invoke;const now=Math.floor(Date.now()/1000);
    const rows=[["New.pdf",60],["Old.pdf",86400*400],["Shot.png",30]].map(([name,age])=>({name,path:"C:/x/"+name,is_dir:false,size:2500000,modified:now-age}));
    window.__TAURI__.core.invoke=(c,a)=>c==="list_dir"?Promise.resolve(a.offset?[]:rows):c==="folder_summary"?Promise.resolve(${JSON.stringify(summary)}):old(c,a);` });

test("dates and sizes read like a person would say them", () => {
  const now = new Date(2026, 11, 23, 15, 0).getTime();
  const at = (...date) => new Date(...date).getTime() / 1000;
  assert.equal(whenOf(at(2026, 11, 23, 0, 5), now), "today");
  assert.equal(whenOf(at(2026, 11, 22, 23, 59), now), "yesterday");
  assert.equal(whenOf(at(2026, 11, 18), now), "week");
  assert.equal(whenOf(at(2026, 11, 1), now), "month");
  assert.equal(whenOf(at(2025, 5, 1), now), "older");
  assert.equal(dateText(at(2026, 11, 23, 14, 55), "en", now), "5 min. ago");
  assert.match(dateText(at(2025, 5, 1), "en", now), /2025/);
  assert.equal(sizeText(2621440, "en"), "2.5 MB");
  assert.equal(sizeText(undefined, "en"), "");
});

test("Downloads opens as a dated list, and what someone chooses is kept", async () => {
  const { page, errors } = await open("C:/Users/me/Downloads", { files: 3, folders: 0, pictures: 1 });
  await page.locator('.tile[data-id="f"]').click();
  await page.locator(".stack-detail").first().waitFor();
  assert.equal(await page.locator(".stack-grid").getAttribute("data-view"), "list");
  assert.ok((await page.locator(".stack-section").allTextContents()).includes("Earlier"));
  assert.equal(await page.locator(".stack-count").textContent(), "3 items");
  await page.getByRole("button", { name: "Sort and view", exact: true }).click();
  await page.getByRole("option", { name: "Icons", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style?.folderView === "icons");
  await page.locator(".stack-close").last().click();
  await page.locator('.tile[data-id="f"]').click();
  await page.locator(".stack-item").filter({ hasText: "New.pdf" }).waitFor();
  assert.equal(await page.locator(".stack-grid").getAttribute("data-view"), "icons");
  assert.deepEqual(errors, []); await page.close();
});

test("a folder of photos opens as a gallery and never covers the bar", async () => {
  const { page, errors } = await open("C:/Users/me/Trip", { files: 40, folders: 1, pictures: 38 });
  await page.locator('.tile[data-id="f"]').click();
  await page.locator('.stack-grid[data-view="gallery"] .stack-item').first().waitFor();
  await page.keyboard.press("n");
  assert.equal(await page.getByRole("searchbox").inputValue(), "n");
  await page.waitForTimeout(500);
  const [stack, bar] = [await page.locator("#stack").boundingBox(), await page.locator("#dock").boundingBox()];
  assert.ok(stack.y + stack.height <= bar.y, JSON.stringify([stack, bar]));
  assert.deepEqual(errors, []); await page.close();
});
