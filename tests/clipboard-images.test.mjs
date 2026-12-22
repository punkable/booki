/* Copied pictures in the clipboard history. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const svg = (w, h, a, b) => "data:image/svg+xml;base64," + Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient></defs><rect width="100%" height="100%" fill="url(#g)"/></svg>`).toString("base64");
const bridge = `{ const real = window.__TAURI__.core.invoke; window.__calls = []; const now = Date.now();
  const list = [{ id: 3, text: "", ts: now - 60000, image: { id: "a".repeat(64), width: 1280, height: 720, bytes: 9 } }, { id: 2, text: "Some words", ts: now - 120000 }, { id: 1, text: "", ts: now - 400000, image: { id: "b".repeat(64), width: 200, height: 900, bytes: 9 } }];
  const src = { ["a".repeat(64)]: "${svg(1280, 720, "#ff8a5c", "#6a4cff")}", ["b".repeat(64)]: "${svg(200, 900, "#2ec4b6", "#1b3a4b")}" };
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]);
    if (cmd === "clipboard_history") return Promise.resolve(list);
    if (cmd === "clipboard_summary") return Promise.resolve({ count: 3, preview: "", image: "a".repeat(64) });
    if (cmd === "clipboard_image") return Promise.resolve(src[args.id]);
    if (cmd === "clipboard_copy_image") return Promise.resolve(true);
    return real(cmd, args); }; }`;

test("pictures are shown whole, found by their size, and copied back as pictures", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [{ id: "c", kind: "widget", widget: "clipboard", style: {} }] }), viewport: { width: 1200, height: 760 }, initScript: bridge });
  await waitForAsyncCondition(page, () => !!document.querySelector(".w-pv-ico.has-picture"));
  assert.match(await page.locator('.tile[data-id="c"]').innerText(), /Image/);
  await page.locator('.tile[data-id="c"]').click();
  const pictures = page.locator(".clip-picture img");
  await waitForAsyncCondition(page, () => [...document.querySelectorAll(".clip-picture img")].filter((img) => img.complete && img.naturalWidth).length === 2);
  assert.match(await page.locator(".clip-row").first().textContent(), /1280 × 720/);
  const boxes = await page.locator(".clip-picture").evaluateAll((all) => all.map((el) => { const r = el.getBoundingClientRect(); return [r.width / r.height, r.height]; }));
  assert.ok(Math.abs(boxes[0][0] - 1280 / 720) < 0.05, "keeps its shape");
  assert.ok(boxes.every(([, height]) => height <= 133), "never taller than the list needs");
  assert.equal(await page.locator(".clip-row").first().getByTitle("Edit", { exact: false }).count(), 0, "a picture has no text to edit");
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await pictures.first().click();
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "clipboard_copy_image" && args.id === "a".repeat(64)));
  assert.equal(await page.evaluate(() => window.__calls.some(([cmd]) => cmd === "clipboard_copy")), false);
  await page.getByRole("searchbox", { name: "Search history", exact: false }).fill("900");
  await waitForAsyncCondition(page, () => document.querySelectorAll(".clip-row").length === 1);
  assert.deepEqual(errors, []); await page.close();
});
