/* Dragging the song from the notch card and the Media panel. */
import test from "node:test";
import assert from "node:assert/strict";
import { clockTime } from "../src/clock-time.js";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const player = (canSeek) => `{ const real = window.__TAURI__.core.invoke; window.__seeks = [];
  window.__song = { title: "Song", artist: "Band", playing: false, thumb: "", art_id: "", position_ms: 50000, duration_ms: 200000, can_seek: ${canSeek}, source: "" };
  window.__TAURI__.core.invoke = (cmd, args) => cmd === "media_info" ? Promise.resolve({ ...window.__song })
    : cmd === "media_seek" ? (window.__seeks.push(args.positionMs), Promise.resolve(!window.__refuse)) : real(cmd, args); }`;
const drag = async (page, bar, from, to) => {
  const box = await bar.boundingBox();
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width * from, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * to, y, { steps: 5 });
  await page.mouse.up();
};
const near = (value, wanted) => assert.ok(Math.abs(value - wanted) < 6000, `${value} is about ${wanted}`);

test("times read like a player's", () => {
  assert.equal(clockTime(0), "0:00");
  assert.equal(clockTime(187000), "3:07");
  assert.equal(clockTime(3729000), "1:02:09");
});

test("the Media panel moves the song with the pointer and the keyboard", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [{ id: "m", kind: "widget", widget: "media" }] }), viewport: { width: 1200, height: 600 }, initScript: player(true) });
  await page.locator('.tile[data-id="m"]').click({ position: { x: 6, y: 6 } });
  const bar = page.locator(".media-seek");
  await bar.waitFor();
  assert.equal(await bar.getAttribute("role"), "slider");
  assert.equal(await page.locator(".media-seek-row").innerText().then((t) => t.replace(/\s+/g, " ")), "0:50 3:20");
  await page.locator(".productivity-panel.is-open").waitFor();
  await page.waitForTimeout(400);
  await drag(page, bar, 0.25, 0.75);
  await waitForAsyncCondition(page, () => window.__seeks.length === 1);
  near(await page.evaluate(() => window.__seeks[0]), 150000);
  await bar.focus();
  await page.keyboard.press("ArrowLeft");
  await waitForAsyncCondition(page, () => window.__seeks.length === 2);
  near(await page.evaluate(() => window.__seeks[1]), 145000);
  await page.keyboard.press("Home");
  await waitForAsyncCondition(page, () => window.__seeks[2] === 0);
  // A player that says no: the bar goes back to where the song is.
  await page.evaluate(() => { window.__refuse = true; });
  await page.keyboard.press("End");
  await waitForAsyncCondition(page, () => window.__seeks.length === 4);
  await page.waitForFunction(() => document.querySelector(".media-seek").getAttribute("aria-valuenow") === "0");
  assert.deepEqual(errors, []); await page.close();
});

test("a player that cannot be moved shows progress only", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [{ id: "m", kind: "widget", widget: "media" }] }), viewport: { width: 1200, height: 600 }, initScript: player(false) });
  await page.locator('.tile[data-id="m"]').click({ position: { x: 6, y: 6 } });
  const bar = page.locator(".media-seek");
  await bar.waitFor();
  await page.waitForTimeout(400);
  assert.equal(await bar.getAttribute("role"), "progressbar");
  assert.equal(await bar.getAttribute("tabindex"), null);
  await drag(page, bar, 0.25, 0.75);
  assert.deepEqual(await page.evaluate(() => window.__seeks), []);
  assert.deepEqual(errors, []); await page.close();
});

test("the notch card seeks without revealing the dock or dragging the notch", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", {
    cfg: makeConfig({ notchMode: "attached", edge: "top", notchVisibility: "always", notchLive: { hoverPreview: true } }), viewport: { width: 320, height: 68 },
    initScript: player(true) + `{ const real = window.__TAURI__.core.invoke; window.__reveals = 0; window.__TAURI__.core.invoke = (cmd, args) => { if (cmd === "notch_reveal" || cmd === "set_dock_edge") window.__reveals++; return real(cmd, args); }; }`,
  });
  await page.hover("#notch-pill");
  await page.waitForFunction(() => document.body.classList.contains("card") && document.getElementById("notch-pill").offsetWidth === 300);
  const bar = page.locator("#nc-bar");
  assert.equal(await bar.getAttribute("role"), "slider");
  await drag(page, bar, 0.3, 0.8);
  await waitForAsyncCondition(page, () => window.__seeks.length === 1);
  near(await page.evaluate(() => window.__seeks[0]), 160000);
  assert.equal(await page.evaluate(() => window.__reveals), 0);
  assert.equal(await page.evaluate(() => document.body.classList.contains("card")), true);
  assert.deepEqual(errors, []); await page.close();
});
