/* Notifications of other apps: opt-in, only the chosen apps, on the notch. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const bridge = (body) => `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); ${body} return real(cmd, args); }; }`;
const arrive = (page, notice) => page.evaluate((payload) => { for (const cb of window.__listeners["booki://app-notice"] || []) cb({ payload }); }, notice);
const message = { id: 7, appId: "Chat!App", app: "Chat", title: "Ana", body: "See you at 5", more: 0 };

test("a message reaches the notch; Open starts the app and clears it from Windows", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({}), initScript: bridge(`if (cmd === "dnd_state") return Promise.resolve(false); if (cmd === "notch_notice") return Promise.resolve(true);`) });
  await arrive(page, message);
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "notch_notice"));
  const notice = await page.evaluate(() => window.__calls.find(([cmd]) => cmd === "notch_notice")[1]);
  assert.equal(notice.title, "Chat: Ana");
  assert.equal(notice.detail, "See you at 5");
  assert.deepEqual(notice.actionLabels, ["Open"]);
  await page.evaluate((id) => { for (const cb of window.__listeners["booki://notice-action"]) cb({ payload: { id, index: 0 } }); }, notice.actionId);
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "app_notice_done" && args.id === 7));
  assert.equal(await page.evaluate(() => window.__calls.find(([cmd]) => cmd === "launch_app")[1].path), "shell:AppsFolder\\Chat!App");
  assert.deepEqual(errors, []); await page.close();
});

test("only the app's name when the text is off, and nothing during Do not disturb", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({}), initScript: bridge(`if (cmd === "dnd_state") return Promise.resolve(!!window.__dnd); if (cmd === "notch_notice") return Promise.resolve(true);`) });
  await arrive(page, { ...message, title: "", body: "", more: 2 });
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "notch_notice"));
  const shown = () => page.evaluate(() => window.__calls.filter(([cmd]) => cmd === "notch_notice").map(([, args]) => [args.title, args.detail]));
  assert.deepEqual(await shown(), [["Chat", "2 more"]]);
  await page.evaluate(() => { window.__dnd = true; for (const cb of window.__listeners["booki://dnd-changed"] || []) cb({ payload: true }); });
  await arrive(page, message);
  await page.waitForTimeout(400);
  assert.equal((await shown()).length, 1);
  assert.deepEqual(errors, []); await page.close();
});

const openNotices = async (page) => { await page.getByRole("navigation").getByRole("button", { name: "Notices", exact: true }).click(); };
const label = "Show Windows notifications on the notch";

test("Settings asks Windows only when switched on, and shows only the chosen apps", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({}), viewport: { width: 1100, height: 800 },
    initScript: bridge(`if (cmd === "app_notices_access") return Promise.resolve("allowed"); if (cmd === "app_notice_sources") return Promise.resolve([{ id: "Chat!App", name: "Chat" }, { id: "Mail!App", name: "Mail" }, ...Array.from({ length: 30 }, (_, i) => ({ id: "x" + i, name: "Other " + i }))]);`) });
  await openNotices(page);
  await page.getByRole("switch", { name: label, exact: true }).waitFor();
  assert.equal(await page.evaluate(() => window.__calls.some(([cmd]) => cmd.startsWith("app_notice"))), false);
  await page.getByRole("switch", { name: label, exact: true }).click();
  // Thirty apps know how to notify: none is listed until someone looks for one.
  await page.getByRole("button", { name: "Add app", exact: true }).click();
  await page.getByRole("searchbox", { name: "Search apps…", exact: true }).fill("cha");
  await page.keyboard.press("Enter");
  await waitForAsyncCondition(page, async () => {
    const rules = (await window.__TAURI__.core.invoke("get_config")).appNotices;
    return rules?.enabled && rules.apps.length === 1 && rules.apps[0].id === "Chat!App";
  });
  assert.equal(await page.evaluate(() => window.__calls.filter(([cmd, args]) => cmd === "app_notices_access" && args.ask).length), 1);
  assert.deepEqual(await page.locator(".app-chip-name").allTextContents(), ["Chat"]);
  await page.keyboard.press("Escape");
  assert.equal(await page.locator(".app-picker-list").count(), 0);
  await page.getByRole("button", { name: /Chat$/ }).click();
  await page.getByText("None yet: choose at least one.").waitFor();
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  assert.deepEqual(errors, []); await page.close();
});

test("without permission Settings says so and opens Windows' page", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ appNotices: { enabled: true, showText: true, apps: [] } }), viewport: { width: 1100, height: 800 },
    initScript: bridge(`if (cmd === "app_notices_access") return Promise.resolve("denied"); if (cmd === "app_notice_sources") return Promise.resolve([]);`) });
  await openNotices(page);
  await page.getByRole("button", { name: "Open permissions", exact: true }).click();
  assert.ok(await page.evaluate(() => window.__calls.some(([cmd, args]) => cmd === "launch_app" && args.path === "ms-settings:privacy-notifications")));
  assert.deepEqual(errors, []); await page.close();
});
