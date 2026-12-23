/* A shortcut of its own for a group, a widget or an app. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, name) => ({ id, kind: "app", name, path: `C:/${id}.exe`, args: [] });
const pinned = [app("a", "Alpha"), { id: "g", kind: "group", name: "Work", path: "", args: [], children: [app("c", "Child"), { id: "w", kind: "widget", widget: "focus", name: "Focus", style: {} }] }];
const spy = (extra = "") => `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); ${extra} return real(cmd, args); }; }`;
const press = (page, id) => page.evaluate((id) => { for (const cb of window.__listeners["booki://activate-pin"] || []) cb({ payload: id }); }, id);

test("the shortcut opens a group, a widget inside it or an app, and closes the group again", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned }), viewport: { width: 1200, height: 600 }, initScript: spy() });
  await press(page, "g");
  await page.locator("#stack.open").waitFor();
  await press(page, "g");
  await page.waitForFunction(() => !document.querySelector("#stack.open"));
  await press(page, "w");
  await page.locator(".productivity-panel.is-open").waitFor();
  await page.keyboard.press("Escape");
  await press(page, "c");
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "launch_app" && args.path === "C:/c.exe"));
  await press(page, "gone");
  assert.deepEqual(errors, []); await page.close();
});

test("a tucked dock comes out for a group's shortcut", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned, autoHideMode: "edge" }), viewport: { width: 1200, height: 600 } });
  await waitForAsyncCondition(page, () => document.body.classList.contains("tucked"));
  await press(page, "g");
  await page.locator("#stack.open").waitFor();
  // The bar slides in a moment after its window shows, and stays.
  await page.waitForFunction(() => !document.body.classList.contains("tucked"));
  await page.waitForTimeout(1000);
  assert.equal(await page.evaluate(() => document.body.classList.contains("tucked")), false);
  assert.equal(await page.locator("#stack.open").count(), 1);
  assert.deepEqual(errors, []); await page.close();
});

test("Settings keeps a free combination and explains one that is in use", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", {
    cfg: makeConfig({ pinned }), viewport: { width: 1100, height: 760 },
    initScript: spy(`if (cmd === "hotkey_check") return Promise.resolve(args.accelerator.endsWith("K") ? "taken" : args.accelerator.endsWith("B") ? "booki" : "ok");`),
  });
  await page.getByRole("navigation").getByRole("button", { name: "Apps & folders", exact: true }).click();
  await page.getByRole("button", { name: "Work", exact: true }).first().dblclick();
  const field = page.getByRole("textbox", { name: "Keyboard shortcut", exact: true });
  await field.waitFor();
  assert.equal(await page.locator('.ui-breadcrumb [aria-current="page"]').innerText(), "Work", "a double click opens the group, not what is under the pointer next");
  await field.focus();
  await page.keyboard.press("Control+Alt+K");
  await page.getByText("Another app already uses Ctrl+Alt+K", { exact: false }).waitFor();
  await page.keyboard.press("Control+Alt+B");
  await page.getByText("Booki already uses Ctrl+Alt+B", { exact: false }).waitFor();
  assert.equal(await field.inputValue(), "");
  await page.keyboard.press("Control+Alt+G");
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[1].hotkey === "Ctrl+Alt+G");
  assert.equal(await page.locator(".hotkey-problem").count(), 0);
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await waitForAsyncCondition(page, async () => !(await window.__TAURI__.core.invoke("get_config")).pinned[1].hotkey);
  assert.deepEqual(errors, []); await page.close();
});
