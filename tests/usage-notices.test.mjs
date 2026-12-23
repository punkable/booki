/* What Rust follows by itself (AI plans, app updates, pins put right) and what
   the dock makes of it. When each is told is tested in Rust. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const mock = `{
  window.__notices = []; window.__reads = [];
  const old = window.__TAURI__.core.invoke;
  window.__TAURI__.core.invoke = (cmd, args) => {
    if (["ai_usage", "app_updates"].includes(cmd)) { window.__reads.push(cmd); return Promise.resolve(cmd === "ai_usage" ? [{ id: "codex", name: "Codex", windows: [{ label: "week", percent: 40, resets_at: 0 }] }] : []); }
    if (cmd === "notch_notice") { window.__notices.push(args.title); return Promise.resolve(true); }
    return old(cmd, args);
  };
}`;
const widget = (kind, style) => ({ id: kind, kind: "widget", widget: kind, name: "", path: "", style });
const send = (page, name, payload) => page.evaluate(([n, p]) => { for (const cb of window.__listeners[n] || []) cb({ payload: p }); }, [name, payload]);
const open = (cfg) => openPage(browser, port, "index.html", { cfg: makeConfig({ autoHideMode: "off", ...cfg }), initScript: mock });

test("nobody's session logs are read without a widget that shows them", async () => {
  for (const pinned of [[], [widget("ai", { aiView: "activity" })]]) {
    const { page, errors } = await open({ pinned });
    await page.waitForTimeout(400);
    assert.deepEqual(await page.evaluate(() => window.__reads), []);
    assert.deepEqual(errors, []); await page.close();
  }
});

test("the AI card asks once and then follows what Rust sends; a renewed quota is told", async () => {
  const { page, errors } = await open({ pinned: [widget("ai")] });
  await waitForAsyncCondition(page, () => document.querySelector('.tile[data-id="ai"]').textContent.includes("60"));
  await send(page, "booki://ai-usage-changed", [{ id: "codex", name: "Codex", windows: [{ label: "week", percent: 90, resets_at: 0 }] }]);
  // The number runs down to its new value.
  await waitForAsyncCondition(page, () => /(^|\D)10\s*%/.test(document.querySelector('.tile[data-id="ai"]').textContent));
  assert.deepEqual(await page.evaluate(() => window.__reads), ["ai_usage"]);
  await send(page, "booki://ai-plan-back", "Codex");
  await waitForAsyncCondition(page, () => window.__notices.length === 1);
  assert.deepEqual(await page.evaluate(() => window.__notices), ["Codex: quota renewed"]);
  assert.deepEqual(errors, []); await page.close();
});

test("the updates card counts what is on offer and says when winget is missing", async () => {
  const update = (id) => ({ id, name: id, current: "1", available: "2", component: false });
  const { page, errors } = await open({ pinned: [widget("updates")], ignoredUpdates: ["b@2"] });
  const text = () => page.locator('.tile[data-id="updates"]').textContent();
  await send(page, "booki://app-updates-changed", { list: [update("a"), update("b"), update("c")] });
  assert.match(await text(), /2/);
  // More of them is told only to who asked for that notice.
  await send(page, "booki://updates-found", 2);
  await page.waitForTimeout(150);
  assert.deepEqual(await page.evaluate(() => window.__notices), []);
  await send(page, "booki://app-updates-changed", { list: null });
  assert.match(await text(), /—/);
  assert.deepEqual(errors, []); await page.close();
});

test("pins that Booki put right by itself wait for an open group", async () => {
  const app = (id) => ({ id, kind: "app", name: id, path: `C:/${id}.exe` });
  const group = { id: "g", kind: "group", name: "Work", path: "", children: [app("x"), app("y")] };
  const { page, errors } = await open({ pinned: [app("a"), group] });
  await page.locator('#dock > [data-id="g"]').click();
  await page.locator("#stack:not(.hidden)").waitFor();
  await page.evaluate(async (next) => { const cfg = await window.__TAURI__.core.invoke("get_config"); await window.__TAURI__.core.invoke("save_config", { config: { ...cfg, pinned: next } }); }, [group]);
  await send(page, "booki://config-changed", { quiet: true });
  await page.waitForTimeout(400);
  assert.equal(await page.locator('#dock > [data-id="a"]').count(), 1);
  assert.equal(await page.locator("#stack:not(.hidden)").count(), 1, "it is not closed under someone's hand");
  await page.keyboard.press("Escape");
  await page.locator('#dock > [data-id="a"]').waitFor({ state: "detached", timeout: 6000 });
  assert.deepEqual(errors, []); await page.close();
});
