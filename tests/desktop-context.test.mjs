import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";
import { sessionRows } from "../src/dock/sessions-model.js";
import { glassEffect, nativeBlurWanted, surfaceAlpha } from "../src/surface.js";

const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

test("ambiguous agent alerts never pick an arbitrary desktop window", () => {
  const events = [{ provider: "claude-app", state: "waiting" }];
  const windows = [["codex", 4], ["claude-app", 5], ["claude-app", 5], ["claude-app", 8]];
  const rows = sessionRows(windows, events);
  assert.deepEqual(rows.map(x => x.hwnd), [null, 5, 8, 4]);
  assert.deepEqual(rows.slice(1).map(x => x.state), ["idle", "idle", "idle"]);
  assert.equal(sessionRows(windows.slice(0, 3), events, "claude")[0].state, "waiting");
});

test("reduced transparency overrides native and alpha-only finishes", () => {
  for (const glassEffect of ["glass", "mica", "acrylic", "translucent"]) {
    const cfg = { surfaceStyle: "glass", glassEffect };
    assert.equal(nativeBlurWanted(cfg), glassEffect !== "translucent");
    assert.equal(surfaceAlpha({ ...cfg, reduceTransparency: true }), 1);
    assert.equal(nativeBlurWanted({ ...cfg, reduceTransparency: true }), false);
  }
  assert.equal(glassEffect({ surfaceStyle: "taskbar", glassEffect: "mica" }), "glass");
});

test("material changes are staged and cancellable", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ surfaceStyle: "glass" }) });
  page.setDefaultTimeout(5000);
  await page.getByRole("navigation").getByRole("button", { name: "Dock", exact: true }).click();
  const row = page.locator(".strength-preview");
  await row.locator("select").selectOption("mica");
  await row.getByText("Cancel").click();
  assert.equal(await row.locator("select").inputValue(), "glass");
  await row.locator("select").selectOption("acrylic");
  await row.getByText("Apply").click();
  await page.waitForFunction(async () => (await window.__TAURI__.core.invoke("get_config")).glassEffect === "acrylic");
  assert.deepEqual(errors, []);
  await page.close();
});

test("activity picker rechecks stale handles before activating a window", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned: [{ id:"ai", kind:"widget", widget:"ai", style:{ aiView:"activity" } }] }),
    initScript: `{
      window.handles = [["chatgpt", 10], ["chatgpt", 11]];
      window.focusedWindows = [];
      const old = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => {
        if (cmd === "agent_windows") return Promise.resolve(window.handles);
        if (cmd === "agent_activity") return Promise.resolve([{provider:"chatgpt",state:"waiting",title:"PRIVATE"}]);
        if (cmd === "focus_window") { window.focusedWindows.push(args.hwnd); return Promise.resolve(true); }
        return old(cmd,args);
      };
    }`
  });
  page.setDefaultTimeout(5000);
  await page.locator('[data-id="ai"]').click();
  const rows = page.locator("button.session-row");
  await rows.first().waitFor();
  assert.equal(await rows.count(), 2);
  assert.doesNotMatch(await page.locator(".session-list").innerText(), /PRIVATE/);
  await page.evaluate(() => window.handles.shift());
  await rows.first().click();
  await page.waitForFunction(() => document.querySelectorAll("button.session-row").length === 1);
  assert.deepEqual(await page.evaluate(() => window.focusedWindows), []);
  await rows.first().click();
  assert.deepEqual(await page.evaluate(() => window.focusedWindows), [11]);
  assert.deepEqual(errors, []);
  await page.close();
});

test("full screen is silent until a permitted critical signal arrives", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ hideInFullscreen:true, notchAgents:true, notchLive:{ criticalPower:false } }),
    initScript: `{
      window.calls = [];
      const old = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => { window.calls.push(cmd); return old(cmd,args); };
    }`
  });
  await page.waitForFunction(() => window.__listeners["booki://fullscreen"]?.length, undefined, {timeout:5000});
  const result = await page.evaluate(() => {
    const send = (key,payload) => window.__listeners["booki://" + key].forEach(fn => fn({payload}));
    send("fullscreen", true);
    send("agent-activity", {provider:"codex",state:"done"});
    const quiet = window.calls.includes("hide_all") && !window.calls.includes("notch_toast");
    send("agent-activity", {provider:"codex",state:"waiting"});
    return [quiet, window.calls.filter(cmd => cmd === "notch_toast").length];
  });
  assert.deepEqual(result, [true,1]);
  assert.deepEqual(errors, []);
  await page.close();
});

test("a Windows attention signal prioritizes the right numbered window", () => {
  const rows = sessionRows([["hermes", 11], ["hermes", 22]], [], null, [22]);
  assert.deepEqual(rows.map(row => [row.hwnd, row.number, row.state]), [[22, 2, "attention"], [11, 1, "idle"]]);
});

test("critical power uses a dedicated reading and ignores charging or stale results", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ hideInFullscreen:true, notchLive:{ criticalPower:true } }),
    initScript: `{
      window.alerts = [];
      window.readings = [];
      const old = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => {
        if (cmd === "battery_status") return new Promise(resolve => window.readings.push(resolve));
        if (cmd === "notch_toast") window.alerts.push(args.title);
        return old(cmd,args);
      };
    }`
  });
  await page.waitForFunction(() => window.__listeners["booki://fullscreen"]?.length, undefined, {timeout:5000});
  const counts = await page.evaluate(async () => {
    const send = payload => window.__listeners["booki://fullscreen"].forEach(fn => fn({payload}));
    const results = [];
    // The dock reads the level once as it starts.
    window.readings.shift()([50, false]);
    for (const [value, stale] of [[[8, false], true], [[7, true], false], [[11, false], false], [[10, false], false]]) {
      send(true);
      if (stale) send(false);
      window.readings.shift()(value);
      await new Promise(resolve => setTimeout(resolve, 20));
      results.push(window.alerts.length);
      if (!stale) send(false);
    }
    return results;
  });
  assert.deepEqual(counts, [0, 0, 0, 1]);
  assert.deepEqual(errors, []);
  await page.close();
});

test("the dock forwards the selected DWM mode alongside its geometry", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ surfaceStyle:"glass", glassEffect:"mica", theme:"dark", nativeMaterial:true }),
    initScript: `{
      window.materials = [];
      const old = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => {
        if (cmd === "set_material") { if (args.shapes.length) window.materials.push(args); return Promise.resolve(true); }
        return old(cmd,args);
      };
    }`
  });
  await page.waitForFunction(() => window.materials.length > 0, undefined, { timeout:5000 });
  assert.deepEqual(await page.evaluate(() => [window.materials.at(-1).effect, window.materials.at(-1).dark]), ["mica", true]);
  assert.deepEqual(errors, []);
  await page.close();
});

test("Both keeps usage next to a private activity list", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned:[{id:"ai", kind:"widget", widget:"ai", style:{aiView:"both",privateActivity:true}}] }),
    initScript: `{
      const old = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd,args) => {
        if (cmd === "agent_windows") return Promise.resolve([["chatgpt",100]]);
        if (cmd === "agent_activity") return Promise.resolve([{provider:"chatgpt", state:"working"}]);
        if (cmd === "ai_usage") return Promise.resolve([{id:"codex",name:"Codex",week_tokens:30}]);
        return old(cmd,args);
      };
    }`
  });
  page.setDefaultTimeout(6000);
  await page.locator("[data-id=ai]").click();
  await page.locator(".reading-card").first().waitFor();
  const text = await page.locator(".session-row").innerText();
  assert.doesNotMatch(text, /ChatGPT/);
  assert.match(text, /working/i);
  assert.match(await page.locator(".reading-card").first().innerText(), /Codex/);
  assert.deepEqual(errors, []);
  await page.close();
});

test("only a recognized flashing desktop app can interrupt full screen", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg:makeConfig({hideInFullscreen:true, notchAgents:true, notchLive:{criticalPower:false}}),
    initScript: `{
      const old = window.__TAURI__.core.invoke;
      window.alerts = [];
      window.__TAURI__.core.invoke = (cmd,args) => {
        if (cmd === "agent_windows") return Promise.resolve([["hermes",42]]);
        if (cmd === "notch_toast") window.alerts.push(args.title);
        return old(cmd,args);
      };
    }`
  });
  await page.waitForFunction(() => window.__listeners["booki://fullscreen"]?.length, undefined, {timeout:6000});
  const result = await page.evaluate(async () => {
    const send = (key,payload) => window.__listeners["booki://" + key].forEach(fn => fn({payload}));
    send("fullscreen", true);
    send("attention-changed", [99]);
    await new Promise(resolve => setTimeout(resolve, 50));
    const before = window.alerts.length;
    send("attention-changed", [99,42]);
    await new Promise(resolve => setTimeout(resolve, 50));
    return [before, ...window.alerts];
  });
  assert.equal(result.length, 2);
  assert.equal(result[0], 0);
  assert.match(result[1], /Hermes/);
  assert.deepEqual(errors, []);
  await page.close();
});
