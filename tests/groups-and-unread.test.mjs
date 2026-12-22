/* Opening everything in a group, and the count of waiting notifications. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id) => ({ id, kind: "app", name: `App ${id}`, path: `C:/${id}.exe`, args: [] });
const group = (style = {}) => ({ id: "g", kind: "group", name: "Work", path: "", args: [], style, children: [app("a"), app("b"), app("c"), { id: "w", kind: "widget", widget: "clock", style: {} }] });
const bridge = `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); if (cmd === "running_windows" || cmd === "list_windows") return Promise.resolve([{ hwnd: 9, title: "B", exe: "c:/b.exe" }]); if (cmd === "app_unread") return Promise.resolve({ solo: 3, a: 2, c: 120 }); return real(cmd, args); }; }`;
const open = (pinned) => openPage(browser, port, "index.html", { cfg: makeConfig({ pinned }), viewport: { width: 1200, height: 600 }, initScript: bridge });
const started = (page) => page.evaluate(() => window.__calls.filter(([cmd]) => ["launch_app", "focus_window"].includes(cmd)).map(([, args]) => args.path || args.hwnd));

test("the group's button opens its apps: open ones come forward first", async () => {
  const { page, errors } = await open([group()]);
  await waitForAsyncCondition(page, () => document.querySelector('[data-id="g"]').dataset.running === "true");
  await page.locator('#dock > [data-id="g"]').click();
  await page.getByRole("button", { name: "Open all", exact: true }).click();
  await waitForAsyncCondition(page, () => window.__calls.filter(([cmd]) => cmd === "launch_app").length === 2);
  assert.deepEqual(await started(page), [9, "C:/a.exe", "C:/c.exe"]);
  assert.equal(await page.locator("#stack.open").count(), 0);
  assert.deepEqual(errors, []); await page.close();
});

test("a group can be set to open together with one click, and Shift looks inside", async () => {
  const { page, errors } = await open([group()]);
  const tile = page.locator('#dock > [data-id="g"]');
  await tile.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open all with one click", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.openAll === true);
  await tile.click();
  await waitForAsyncCondition(page, () => window.__calls.filter(([cmd]) => cmd === "launch_app").length >= 2);
  assert.equal(await page.locator("#stack.open").count(), 0);
  await tile.click({ modifiers: ["Shift"] });
  await page.locator("#stack.open").waitFor();
  assert.deepEqual(errors, []); await page.close();
});

test("waiting notifications count on the icon, summed on a group, and go away", async () => {
  const { page, errors } = await open([app("solo"), group()]);
  const badge = (id) => page.locator(`#dock > [data-id="${id}"] > .unread`);
  await badge("solo").waitFor();
  assert.equal(await badge("solo").textContent(), "3");
  assert.equal(await badge("g").textContent(), "99+");
  await page.locator('#dock > [data-id="g"]').click();
  assert.equal(await page.locator('.stack-item[data-child-id="a"] .unread').textContent(), "2");
  await page.evaluate(() => { for (const cb of window.__listeners["booki://unread-changed"]) cb({ payload: { a: 1 } }); });
  await badge("solo").waitFor({ state: "detached" });
  assert.equal(await badge("g").textContent(), "1");
  assert.deepEqual(errors, []); await page.close();
});
