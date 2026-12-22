/* What the dock shows of a focus block and of Windows' Do not disturb. Rust
   does the switching and the final notification (src-tauri/src/focus.rs). */
import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

let srv, port, browser;
test.before(async () => { ({ srv, port } = await serveDist()); browser = await launchBrowser(); });
test.after(async () => { await browser?.close(); srv?.close(); });

const focus = (style = {}) => ({ id: "w-focus", kind: "widget", widget: "focus", style });
const spy = `{ const real = window.__TAURI__.core.invoke; window.__calls = [];
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push(cmd); return cmd === "dnd_state" ? Promise.resolve(!!window.__dnd) : real(cmd, args); }; }`;
const dnd = (page, on) => page.evaluate((on) => { window.__dnd = on; for (const cb of window.__listeners["booki://dnd-changed"] || []) cb({ payload: on }); }, on);
const badge = (page) => page.locator('[data-widget="focus"] .focus-dnd-badge').count();

test("the Focus card shows the moon while Windows holds notifications", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [focus({ minutes: 25 })] }), initScript: spy });
  await page.locator('[data-widget="focus"]').waitFor();
  assert.equal(await badge(page), 0);
  await dnd(page, true);
  assert.equal(await badge(page), 1);
  await dnd(page, false);
  assert.equal(await badge(page), 0);
  assert.deepEqual(errors, []); await page.close();
});

test("starting a block from the panel saves when it ends and whether it is quiet; the page switches nothing itself", async () => {
  const cfg = makeConfig({ pinned: [focus({ minutes: 25 })] });
  const { page, errors } = await openPage(browser, port, "index.html", { cfg, viewport: { width: 1200, height: 600 }, initScript: spy });
  await page.locator('#dock > [data-widget="focus"]').click();
  assert.equal(await page.locator(".focus-option-dnd").getAttribute("aria-checked"), "false", "off until chosen");
  await page.locator(".focus-option-dnd").click();
  await page.locator(".focus-primary").click();
  await waitForAsyncCondition(page, async () => {
    const { style } = (await window.__TAURI__.core.invoke("get_config")).pinned[0];
    return style.dnd === true && style.endsAt > Date.now() + 24 * 60000;
  });
  await page.locator(".focus-primary").click();
  await waitForAsyncCondition(page, async () => !(await window.__TAURI__.core.invoke("get_config")).pinned[0].style.endsAt);
  assert.equal(await page.evaluate(() => window.__calls.some((cmd) => ["set_dnd", "dnd_restore", "notify"].includes(cmd))), false);
  assert.deepEqual(errors, []); await page.close();
});
