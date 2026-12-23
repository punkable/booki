/* Defects found in the audit before 1.2.1, each on the path that failed. */
import test from "node:test";
import assert from "node:assert/strict";
import { hotkeyFromEvent } from "../src/settings/hotkey-labels.js";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const fire = (page, name, payload = null) => page.evaluate(([name, payload]) => {
  for (const cb of window.__listeners[name] || []) cb({ payload });
}, [name, payload]);
const app = (id, name) => ({ id, kind: "app", name, path: `C:/${id}.exe`, args: [] });
/** Answer some commands from the test and keep a log of every call. */
const bridge = (answers) => `{ const real = window.__TAURI__.core.invoke; window.__calls = []; const answers = { ${answers} };
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); return cmd in answers ? answers[cmd](args) : real(cmd, args); }; }`;

test("a shortcut goes by the key pressed, not by the character Shift gives it", () => {
  const press = (key, code, mods = {}) => hotkeyFromEvent({ key, code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
  assert.equal(press("!", "Digit1", { ctrlKey: true, shiftKey: true }), "Ctrl+Shift+1");
  assert.equal(press("K", "KeyK", { ctrlKey: true, shiftKey: true }), "Ctrl+Shift+K");
  assert.equal(press("a", "KeyQ", { altKey: true }), "Alt+A", "the letter on the key, on any layout");
  assert.equal(press("й", "KeyQ", { altKey: true }), "Alt+Q", "a layout without Latin letters");
  assert.equal(press("_", "Minus", { ctrlKey: true, shiftKey: true }), "Ctrl+Shift+-");
  assert.equal(press(" ", "Space", { ctrlKey: true }), "Ctrl+Space");
  assert.equal(press("k", "KeyK"), "", "a modifier is required");
  assert.equal(press("Shift", "ShiftLeft", { shiftKey: true }), "");
});

test("Settings says when another app owns the shortcut", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", {
    cfg: makeConfig(), viewport: { width: 1100, height: 760 },
    initScript: bridge(`apply_hotkeys: () => Promise.reject("Shortcut not available: Ctrl+Shift+K")`),
  });
  await page.getByRole("navigation").getByRole("button", { name: "System", exact: true }).click();
  const field = page.locator(".hotkey input").first();
  await field.focus();
  await page.keyboard.press("Control+Shift+K");
  await page.getByText("Another app already uses Ctrl+Shift+K.", { exact: false }).waitFor();
  assert.deepEqual(errors, []);
  await page.close();
});

test("an app that cannot be opened says so", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned: [app("gone", "Gone")] }),
    initScript: bridge(`launch_app: () => Promise.reject("failed to launch")`),
  });
  await page.locator('.tile[data-id="gone"]').click();
  await page.getByText("Gone could not be opened.", { exact: false }).waitFor();
  assert.equal(await page.locator('.tile[data-id="gone"].launching').count(), 0);
  assert.deepEqual(errors, []);
  await page.close();
});

test("an app inside a group comes forward when it is already open", async () => {
  const group = { id: "g", kind: "group", name: "Work", path: "", args: [], children: [app("c", "Child"), app("d", "Other")] };
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned: [group] }),
    initScript: bridge(`open_apps: () => Promise.resolve({ windows: [{ hwnd: 42, title: "Child", exe: "C:/c.exe" }], pins: { c: [42] } })`),
  });
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "open_apps"));
  await page.locator('.tile[data-id="g"]').click();
  await page.locator('.stack-item[data-child-id="c"]').click();
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "focus_window"));
  assert.equal(await page.evaluate(() => window.__calls.some(([cmd]) => cmd === "launch_app")), false);
  await page.locator('.tile[data-id="g"]').click();
  await page.locator('.stack-item[data-child-id="d"]').click();
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "launch_app" && args.path === "C:/d.exe"));
  assert.deepEqual(errors, []);
  await page.close();
});

test("the dock asks what is in front when it loads instead of waiting for a change", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "smart", pinned: [app("a", "Alpha")] }),
    initScript: bridge(`scene_snapshot: () => Promise.resolve({ desktop: false, occluded: true, fullscreen: false })`),
  });
  await waitForAsyncCondition(page, () => document.body.classList.contains("tucked"));
  assert.deepEqual(errors, []);
  await page.close();
});

test("the Media panel follows the song that is playing", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned: [{ id: "m", kind: "widget", widget: "media" }] }),
    initScript: `window.__song = "First";` + bridge(`media_info: () => Promise.resolve({ title: window.__song, artist: "Band", playing: true, thumb: "", source: "" })`),
  });
  await page.locator('.tile[data-id="m"]').click({ position: { x: 6, y: 6 } });
  const title = page.locator(".media-now strong");
  await title.getByText("First").waitFor();
  await page.evaluate(() => { window.__song = "Second"; });
  await fire(page, "booki://media-changed");
  await title.getByText("Second").waitFor();
  assert.deepEqual(errors, []);
  await page.close();
});

test("a task being typed survives another change in the Focus panel", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ pinned: [{ id: "f", kind: "widget", widget: "focus", style: { minutes: 25, tasks: [{ id: "1", text: "Ship", done: false }] } }] }),
  });
  await page.locator('.tile[data-id="f"]').click();
  await page.locator(".focus-new-task").fill("Half a tho");
  await page.locator(".focus-task input[type=checkbox]").first().check();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks[0].done === true);
  assert.equal(await page.locator(".focus-new-task").inputValue(), "Half a tho");
  assert.deepEqual(errors, []);
  await page.close();
});
