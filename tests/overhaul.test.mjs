import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
let srv, port, browser;
test.before(async () => { ({ srv, port } = await serveDist()); browser = await launchBrowser(); });
test.after(async () => { await browser?.close(); srv?.close(); });
const pin = (widget, style = {}) => ({ id: `w-${widget}`, kind: "widget", widget, style });

test("dashboard applies scenarios without replacing pins and stays inside a small window", async () => {
  const cfg = makeConfig({ pinned: [pin("clock")] });
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg, viewport: { width: 520, height: 650 } });
  const navigation = await page.locator(".nav-item").evaluateAll((buttons) => buttons.map((button) => button.getBoundingClientRect().toJSON()));
  assert.ok(navigation.every((rect) => rect.y >= 0 && rect.bottom <= 650), "navigation stays on screen");
  await page.getByRole("navigation").getByRole("button", { name: "Dock", exact: true }).click();
  await page.getByRole("radio", { name: /^When a window covers it/ }).click();
  await page.waitForTimeout(300);
  const saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config"));
  assert.equal(saved.autoHideMode, "smart"); assert.deepEqual(saved.pinned, cfg.pinned);
  assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
  await page.getByRole("navigation").getByRole("button", { name: "Home", exact: true }).click();
  await page.getByRole("button", { name: /^Add widget/ }).click();
  assert.equal(await page.locator(".catalog-card").count(), 18);
  assert.equal(await page.locator(".catalog-preview .w-card").count(), 18);
  assert.deepEqual(errors, []); await page.close();
});

test("adding apps displays local usage in order and reaches every installed app", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html");
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd === "frequent_apps") return Promise.resolve([{ name: "Zed", path: "C:/zed.exe", runs: 50 }, { name: "Atom", path: "C:/atom.exe", runs: 3 }]);
      if (cmd === "list_installed_apps") return Promise.resolve([{ name: "Apps", items: Array.from({ length: 90 }, (_, i) => ({ name: `App ${String(i).padStart(3, "0")}`, path: `C:/app${i}.lnk` })) }]);
      return old(cmd, args);
    };
  });
  await page.getByRole("button", { name: "Apps & folders", exact: true }).click();
  await page.getByRole("button", { name: "Add apps", exact: true }).click();
  await page.getByRole("button", { name: "Add app: Zed", exact: true }).waitFor();
  assert.deepEqual((await page.locator(".app-card-name").allTextContents()).slice(0, 2), ["Zed", "Atom"]);
  await page.getByRole("button", { name: "Add app: Zed", exact: true }).click();
  await page.waitForTimeout(300);
  const saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config")); assert.equal(saved.pinned[0].name, "Zed");
  assert.equal(await page.locator(".app-card").filter({ hasText: "App 089" }).count(), 1);
  assert.deepEqual(errors, []); await page.close();
});

test("local timer and task panel persist and Escape closes the panel", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [pin("focus"), pin("calendar")] }), viewport: { width: 1200, height: 600 } });
  await page.locator('#dock > [data-widget="focus"]').click();
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.waitForTimeout(250);
  let saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config")); assert.ok(saved.pinned[0].style.endsAt > Date.now());
  await page.keyboard.press("Escape"); assert.equal(await page.locator(".productivity-panel:not(.is-closing)").count(), 0);
  await page.locator('#dock > [data-widget="focus"]').click();
  await page.getByRole("textbox", { name: "Add task" }).fill('<img src=x onerror=alert(1)>');
  await page.getByRole("button", { name: "Add task" }).click();
  await page.waitForTimeout(250);
  assert.equal(await page.locator(".focus-task img").count(), 0);
  await page.locator('.focus-task input[type="checkbox"]').check(); await page.waitForTimeout(250);
  saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config")); assert.equal(saved.pinned[0].style.tasks[0].done, true);
  await page.keyboard.press("Escape");
  await page.locator('#dock > [data-widget="calendar"]').click(); assert.ok(await page.locator(".focus-calendar .today").count());
  assert.deepEqual(errors, []); await page.close();
});

test("weather stays offline until a city is chosen and requests are cached", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [pin("weather")] }), viewport: { width: 1200, height: 600 } });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke; window.__weatherRequests = 0;
    window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd === "weather_search") return Promise.resolve([{ name: "Santiago", country: "Chile", latitude: -33.45, longitude: -70.66 }]);
      if (cmd === "weather_current") { window.__weatherRequests++; return Promise.resolve({ temperature_2m: 22, temperature_max: 24, temperature_min: 12 }); }
      if (cmd === "weather_forecast") {
        window.__forecastRequests = (window.__forecastRequests || 0) + 1;
        return Promise.resolve({
          now: { temperature: 21.6, code: 2, isDay: 1 }, today: { max: 24, min: 12 },
          hours: [18, 19, 20, 21].map((h, i) => ({ time: `2026-10-10T${h}:00`, temperature: 20 - i, code: i === 3 ? 61 : 3, precipitation: i === 3 ? 70 : 0, isDay: 1 })),
          days: ["11", "12", "13"].map((d) => ({ date: `2026-10-${d}`, code: 61, max: 19, min: 11, precipitation: 80 })),
        });
      }
      return old(cmd, args);
    };
  });
  await page.waitForTimeout(1500); assert.equal(await page.evaluate(() => window.__weatherRequests), 0);
  await page.locator('#dock > [data-widget="weather"]').click();
  assert.equal(await page.locator(".weather-forecast").count(), 0, "no forecast before a city is chosen");
  await page.getByRole("searchbox", { name: "City", exact: true }).fill("Santiago");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await page.getByRole("button", { name: "Santiago, Chile", exact: true }).click();
  await page.waitForFunction(() => /Santiago · 24°\/12°/.test(document.querySelector('#dock > [data-widget="weather"]')?.innerText || ""), undefined, { timeout: 5000 });
  assert.equal(await page.evaluate(() => window.__weatherRequests), 1);
  assert.match(await page.locator('#dock > [data-widget="weather"]').innerText(), /22°/);
  assert.match(await page.locator('#dock > [data-widget="weather"]').innerText(), /Santiago · 24°\/12°/);
  const forecast = page.locator(".weather-forecast");
  assert.match(await forecast.locator(".weather-now").innerText(), /22°[\s\S]*Santiago[\s\S]*Partly cloudy[\s\S]*High 24° · Low 12°/);
  assert.equal(await forecast.locator(".weather-hours li").count(), 4);
  assert.equal(await forecast.locator(".weather-days li").count(), 3);
  assert.equal(await forecast.getByRole("img", { name: "Rain" }).count(), 4);
  assert.equal(await forecast.getByLabel("Chance of rain 70%").count(), 1);
  await page.getByRole("radio", { name: "Fahrenheit" }).click();
  await page.waitForTimeout(300);
  assert.match(await forecast.locator(".weather-temp").innerText(), /71°/);
  assert.equal(await page.getByRole("radio", { name: "Fahrenheit" }).getAttribute("aria-checked"), "true");
  assert.equal(await page.evaluate(() => window.__forecastRequests), 1, "the forecast is cached per city");
  assert.deepEqual(errors, []); await page.close();
});

test("a crowded bar keeps shrinking its icons until they all fit", async () => {
  const items = Array.from({ length: 16 }, (_, i) => ({ id: `a-${i}`, kind: "app", path: `C:/${i}.exe`, name: `App ${i}` }));
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: items, iconSize: 48, spacing: 10 }), viewport: { width: 860, height: 500 } });
  assert.equal(await page.locator("body.dock-overflow").count(), 0, "the gaps take room too");
  const size = await page.locator("#dock > .tile").first().evaluate((el) => parseInt(getComputedStyle(el).getPropertyValue("--size"), 10));
  assert.ok(size >= 30 && size < 48, String(size));
  assert.ok(await page.locator("#dock").evaluate((el) => el.getBoundingClientRect().right <= innerWidth));
  assert.deepEqual(errors, []); await page.close();
});

test("scroll overflow keeps chosen icon size and new widgets work vertically", async () => {
  const items = Array.from({ length: 12 }, (_, i) => ({ id: `a-${i}`, kind: "app", path: `C:/${i}.exe`, name: `App ${i}` }));
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: items, overflowMode: "scroll", iconSize: 48 }), viewport: { width: 400, height: 500 } });
  assert.equal(await page.locator("body.dock-overflow").count(), 1);
  assert.equal(await page.locator("#dock > .tile").first().evaluate((el) => getComputedStyle(el).getPropertyValue("--size")), "48px");
  assert.deepEqual(errors, []); await page.close();
  const vertical = await openPage(browser, port, "index.html", { cfg: makeConfig({ edge: "left", pinned: [pin("focus"), pin("clock"), pin("calendar"), pin("weather")] }), viewport: { width: 500, height: 900 } });
  const widths = await vertical.page.locator("#dock > .tile.widget").evaluateAll((tiles) => tiles.map((tile) => tile.getBoundingClientRect().width));
  assert.ok(widths.every((width) => Math.abs(width - widths[0]) < 1)); assert.deepEqual(vertical.errors, []); await vertical.page.close();
});


test("settings preserve edits during a delayed save and an external dock update", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { viewport: { width: 960, height: 760 } });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    window.__saving = false;
    window.__TAURI__.core.invoke = async (cmd, args) => {
      if (cmd === "save_config") { window.__saving = true; await new Promise((resolve) => setTimeout(resolve, 700)); }
      return old(cmd, args);
    };
  });
  await page.getByRole("navigation").getByRole("button", { name: "Dock", exact: true }).click();
  await page.getByRole("radio", { name: /^When a window covers it/ }).click();
  await page.waitForFunction(() => window.__saving);
  await page.getByRole("radio", { name: /^Whenever you're not using it/ }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Notch", exact: true }).click();
  await page.getByRole("radio", { name: "On hover", exact: true }).click();
  await page.evaluate(async () => {
    await window.__TAURI__.core.invoke("save_config", { patch: { pinned: [{ id: "external", kind: "app", name: "External", path: "C:/external.exe" }] } });
    for (const cb of window.__listeners["booki://config-changed"] || []) cb({ payload: null });
  });
  await waitForAsyncCondition(page, async () => {
    const saved = await window.__TAURI__.core.invoke("get_config");
    return saved.autoHideMode === "edge" && saved.notchTrigger === "hover";
  });
  const saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config"));
  assert.equal(saved.autoHideMode, "edge"); assert.equal(saved.notchTrigger, "hover");
  assert.equal(saved.pinned[0].name, "External");
  await page.getByRole("navigation").getByRole("button", { name: "Dock", exact: true }).click();
  assert.equal(await page.getByRole("radio", { name: /^Whenever you're not using it/ }).getAttribute("aria-checked"), "true");
  assert.deepEqual(errors, []); await page.close();
});

test("unavailable media widgets can be recovered from the dock menu", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [pin("clock"), pin("media", { hideWhenUnavailable: true })] }) });
  assert.equal(await page.locator('[data-widget="media"].conditionally-hidden').count(), 1);
  await page.locator("#dock").dispatchEvent("contextmenu", { clientX: 800, clientY: 300 });
  await page.getByRole("menuitem", { name: "Organize", exact: true }).click();
  await page.getByRole("menuitem", { name: "Media", exact: true }).click();
  await page.waitForTimeout(400);
  assert.equal(await page.locator('[data-widget="media"].conditionally-hidden').count(), 0);
  const saved = await page.evaluate(() => window.__TAURI__.core.invoke("get_config"));
  assert.equal(saved.pinned[1].style.hideWhenUnavailable, false);
  assert.deepEqual(errors, []); await page.close();
});

test("built-in icon previews use SVG data instead of requesting lib URLs", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned: [{ id: "terminal", kind: "app", name: "Terminal", path: "C:/terminal.exe", icon: "lib:terminal:badge" }] }) });
  const src = await page.locator(".live-preview-app img").getAttribute("src");
  assert.match(src, /^data:image\/svg\+xml/);
  assert.deepEqual(errors, []); await page.close();
});

test("the Home dock preview shows example values instead of empty placeholders", async () => {
  const cfg = makeConfig({ pinned: [pin("clock"), pin("tasks"), pin("weather")] });
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg, viewport: { width: 1180, height: 760 } });
  const values = await page.locator(".preview-static .w-value").allTextContents();
  assert.equal(values.length, 3);
  assert.ok(values.every((value) => value && value !== "…"), `preview values: ${values.join(", ")}`);
  assert.deepEqual(errors, []); await page.close();
});
