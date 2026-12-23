/* Readings that change all the time are only asked of Rust while on screen. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const w = (id) => ({ id, kind: "widget", widget: id, name: id, style: {} });
const spy = `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); return real(cmd, args); }; }`;
const followed = (page) => page.evaluate(() => window.__calls.filter(([cmd]) => cmd === "follow_readings").map(([, args]) => args.kinds.join()));
const send = (page, name, payload) => page.evaluate(([name, payload]) => { for (const cb of window.__listeners[name] || []) cb({ payload }); }, [name, payload]);

test("the bar follows what it shows and stops while tucked away", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [w("system"), w("wifi"), w("bluetooth")] }), initScript: spy });
  assert.deepEqual(await followed(page), ["bluetooth,stats,wifi"]);
  await send(page, "booki://stats-changed", { cpu: 71, mem: 12, disk: 3 });
  await page.waitForFunction(() => document.querySelector('.tile[data-id="system"]').textContent.includes("71"));
  await send(page, "booki://wifi-changed", { adapter: true, connected: true, ssid: "Casa", signal: 80 });
  await send(page, "booki://bluetooth-changed", { on: true });
  assert.match(await page.locator('.tile[data-id="wifi"]').textContent(), /Casa/);
  assert.equal(await page.locator('.tile[data-id="bluetooth"]').evaluate((el) => el.classList.contains("off")), false);
  // A fullscreen app hides the dock; nobody sees them now.
  await send(page, "booki://scene", { fullscreen: true });
  await waitForAsyncCondition(page, () => window.__calls.filter(([cmd]) => cmd === "follow_readings").at(-1)[1].kinds.length === 0);
  assert.deepEqual(errors, []); await page.close();
});

test("a dock without them never asks, and no card polls the clipboard", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [w("clipboard")] }), initScript: spy });
  await page.waitForTimeout(5000);
  assert.deepEqual(await followed(page), []);
  assert.equal(await page.evaluate(() => window.__calls.filter(([cmd]) => cmd === "clipboard_summary").length), 1);
  await send(page, "booki://clip-history-changed", { count: 4, preview: "fresh words", image: null });
  await page.waitForFunction(() => document.querySelector('.tile[data-id="clipboard"]').textContent.includes("fresh words"));
  assert.deepEqual(errors, []); await page.close();
});

test("changing one pin leaves the other tiles, and what they show, alone", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [
      { id: "a", name: "Editor", path: "C:/a.exe", args: [], kind: "app" }, { id: "b", name: "Mail", path: "C:/b.exe", args: [], kind: "app" },
      { id: "dev", name: "Devices", path: "", args: [], kind: "widget", widget: "devices" },
    ] }),
    initScript: `{ window.__asked = 0; const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (c, a) => {
      if (c !== "device_batteries") return old(c, a);
      window.__asked++; return Promise.resolve([{ name: "MX Master 3S", level: 60, kind: "mouse" }]); }; }`,
  });
  await page.locator('[data-id="dev"] .w-ring-num', { hasText: "60" }).waitFor();
  await page.evaluate(() => document.querySelectorAll("#dock > .tile").forEach((tile) => { tile.__kept = true; }));
  await page.locator('#dock > [data-id="b"]').click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove from dock" }).click();
  await page.waitForFunction(() => !document.querySelector('#dock > [data-id="b"]'));
  // Another window saved the settings: same pins, nothing to draw again.
  await page.evaluate(() => { for (const cb of window.__listeners["booki://config-changed"] || []) cb({ payload: {} }); });
  await page.waitForTimeout(300);
  assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll("#dock > .tile")].map((tile) => [tile.dataset.id, !!tile.__kept])), [["a", true], ["dev", true]]);
  assert.equal(await page.locator('[data-id="dev"] .w-ring-num').textContent(), "60");
  assert.equal(await page.evaluate(() => window.__asked), 1, "the devices are asked by Rust, not by every click");
  assert.deepEqual(errors, []);
  await page.close();
});
