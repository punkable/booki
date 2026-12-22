/* Whatever way something is opened, a failure is said. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const cfg = makeConfig({ language: "en", pinned: [
  { id: "gone", kind: "app", name: "Gone", path: "C:/gone.exe", args: [] },
  { id: "docs", kind: "folder", name: "Papers", path: "Z:/papers" },
] });
const refuse = `{ const real = window.__TAURI__.core.invoke; window.__asked = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__asked.push(cmd); return cmd === "launch_app" ? Promise.reject("not found") : real(cmd, args); }; }`;
const said = (page, name) => page.waitForFunction((name) => document.body.textContent.includes(`${name} could not be opened`), name, { timeout: 4000 });

test("opening from the menu or with the middle button says when it fails", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg, initScript: refuse });
  await page.locator('#dock [data-id="gone"]').click({ button: "right" });
  await page.locator("#ctx-menu").getByText("Open", { exact: true }).click();
  await said(page, "Gone");
  await page.locator('#dock [data-id="docs"]').click({ button: "middle" });
  await said(page, "Papers");
  assert.deepEqual(errors, []); await page.close();
});

test("the dock tells the reminders it is listening", async () => {
  const { page } = await openPage(browser, port, "index.html", { cfg, initScript: refuse });
  await waitForAsyncCondition(page, () => window.__asked.includes("reminders_ready"));
  await page.close();
});
