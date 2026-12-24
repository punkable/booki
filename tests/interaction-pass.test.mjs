import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";

const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });
const app = { id: "a", kind: "app", name: "Editor", path: "C:/Editor.exe", args: [] };
const config = page => page.evaluate(() => window.__TAURI__.core.invoke("get_config"));
const viewport = { width: 1100, height: 760 };

test("first run leads to the gallery and dragging onto the dock pins only once", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { viewport, cfg: makeConfig({ onboarded: false, pinned: [app] }) });
  await page.locator(".coach-btn").click({ timeout: 5000 });
  const item = page.locator(".add-wcell:not(.pinned)").first();
  await item.waitFor({ timeout: 5000 });
  await item.dragTo(page.locator("#dock"), { timeout: 5000 });
  await page.waitForFunction(() => document.querySelectorAll("#dock .tile[data-id]").length === 2, undefined, { timeout: 4000 });
  const saved = await config(page);
  assert.equal(saved.onboarded, true);
  assert.equal(saved.pinned.length, 2);
  assert.equal(saved.pinned[1].kind, "widget");
  assert.deepEqual(errors, []);
  await page.close();
});

test("releasing away from both dock and unpin zone retains the pin", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { viewport, cfg: makeConfig({ pinned: [app] }) });
  await page.locator('#dock .tile[data-id="a"]').hover();
  await page.mouse.down();
  await page.mouse.move(180, 200, { steps: 6 });
  await page.locator(".unpin-zone").waitFor({ timeout: 3000 });
  await page.mouse.up();
  await page.locator(".unpin-zone").waitFor({ state: "detached", timeout: 3000 });
  assert.equal((await config(page)).pinned[0].id, "a");
  assert.deepEqual(errors, []);
  await page.close();
});

test("Home tips can be turned off and the glass changes as its slider moves", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { viewport, cfg: makeConfig({ surfaceStyle: "glass", materialStrength: 60, pinned: [1, 2, 3].map((n) => ({ ...app, id: `a${n}`, path: `C:/${n}.exe` })) }) });
  await page.getByRole("button", { name: "Turn off tips" }).click({ timeout: 5000 });
  await page.waitForFunction(async () => (await window.__TAURI__.core.invoke("get_config")).homeTips === false, undefined, { timeout: 4000 });
  await page.getByRole("navigation").getByRole("button", { name: "Appearance", exact: true }).click();
  await page.getByRole("slider", { name: "Glass opacity" }).press("ArrowRight");
  await page.waitForFunction(async () => (await window.__TAURI__.core.invoke("get_config")).materialStrength === 61, undefined, { timeout: 4000 });
  assert.deepEqual(errors, []);
  await page.close();
});

test("a new dock starts by filling it, before its settings and without tips", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { viewport, cfg: makeConfig({ pinned: [] }) });
  await page.locator(".setup-card").waitFor();
  const order = await page.evaluate(() => { const top = (sel) => document.querySelector(sel).getBoundingClientRect().top; return top(".setup-card") < top(".quick-grid"); });
  assert.ok(order);
  assert.equal(await page.getByRole("button", { name: "Turn off tips" }).count(), 0);
  assert.equal(await page.locator(".home-stats").count(), 0, "three zeros say nothing");
  assert.deepEqual(errors, []);
  await page.close();
});

test("video requires playback and follows the user's video rule", async () => {
  for (const hideVideo of [true, false]) {
    const { page, errors } = await openPage(browser, port, "notch.html", {
      cfg: makeConfig({ edge: "bottom", notchVisibility: "auto", notchLive: { hideVideo } }),
      initScript: `{
        const real = window.__TAURI__.core.invoke;
        window.__TAURI__.core.invoke = (cmd,args) => cmd === "foreground_place" ? Promise.resolve("video")
          : cmd === "media_info" ? Promise.resolve({title:"Film", playing: !!window.playing}) : real(cmd,args);
      }`,
    });
    assert.equal(await page.locator("body.away").count(), 0);
    await page.evaluate(() => {
      window.playing = true;
      for (const cb of window.__listeners["booki://media-changed"] || []) cb({payload:null});
    });
    await page.waitForTimeout(450);
    assert.equal(await page.locator("body.away").count(), Number(hideVideo));
    assert.deepEqual(errors, []);
    await page.close();
  }
});

test("the optional notch preview opens only when enabled on a horizontal edge", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", {
    cfg: makeConfig({ notchTrigger: "click", notchVisibility: "always", notchLive: { hoverPreview: true } }),
    initScript: `{
      const real = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => cmd === "media_info"
        ? Promise.resolve({ title: "Track", artist: "Band", playing: true }) : real(cmd,args);
    }`,
  });
  await page.hover("#notch-pill");
  await page.locator("body.card").waitFor({ timeout: 4000 });
  assert.deepEqual(errors, []);
  await page.close();
});

test("the end button stays above the focused pin and undo works on every edge", async () => {
  for (const edge of ["top", "left", "bottom", "right"]) {
    const { page, errors } = await openPage(browser, port, "index.html", { viewport, cfg: makeConfig({ edge, pinned: [app] }) });
    const end = page.locator(".gallery-edge");
    const pos = await end.boundingBox();
    await page.mouse.move(pos.x + pos.width / 2, pos.y + pos.height / 2);
    await page.waitForFunction(() => getComputedStyle(document.querySelector(".gallery-edge")).opacity === "1", undefined, { timeout: 4000 });
    await end.click();
    await page.locator("#stack.open .add-wcell").first().waitFor();
    await page.keyboard.press("Escape");
    const tile = page.locator('#dock .tile[data-id="a"]');
    await tile.hover();
    await page.mouse.down();
    await page.mouse.move(viewport.width / 2, viewport.height / 2, { steps: 8 });
    const zone = await page.locator(".unpin-zone").boundingBox();
    await page.mouse.move(zone.x + zone.width / 2, zone.y + zone.height / 2, { steps: 6 });
    await page.mouse.up();
    await page.locator("#undo-toast:not(.hidden) button").click();
    await tile.waitFor();
    assert.deepEqual((await config(page)).pinned.map(p => p.id), ["a"], edge);
    assert.deepEqual(errors, []);
    await page.close();
  }
});
