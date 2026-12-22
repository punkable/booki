/* The launcher on the dock: sums, files, and things done by name. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const bridge = `{ const real = window.__TAURI__.core.invoke; window.__calls = [];
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]);
    if (cmd === "search_files") return Promise.resolve([{ path: "C:\\\\Users\\\\me\\\\Report 2026.pdf", name: "Report 2026.pdf", place: "C:\\\\Users\\\\me", is_dir: false }]);
    if (cmd === "profile_list") return Promise.resolve(["Work", "Home"]);
    if (cmd === "dnd_state") return Promise.resolve(false);
    if (cmd === "volume_info") return Promise.resolve([40, false]);
    return real(cmd, args); }; }`;
const launcher = async (cfg = {}) => {
  const opened = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [{ id: "f", kind: "widget", widget: "focus", name: "Focus", style: {} }], lastProfile: "Home", ...cfg }), viewport: { width: 1200, height: 760 }, initScript: bridge });
  const { page } = opened;
  await page.evaluate(() => { for (const cb of window.__listeners["booki://launcher"]) cb({}); });
  await page.locator("#stack.open").waitFor();
  const box = page.getByRole("combobox");
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "profile_list"));
  return { ...opened, box };
};
const called = (page, name) => page.evaluate((name) => window.__calls.filter(([cmd]) => cmd === name).map(([, args]) => args), name);
const rows = (page) => page.locator(".launcher-row").evaluateAll((all) => all.map((row) => row.querySelector(".add-name, strong").firstChild.textContent));

test("a sum is answered while typing and Enter copies it", async () => {
  const { page, box, errors } = await launcher();
  await box.fill("15% of 80");
  assert.equal(await page.locator(".launcher-answer strong").textContent(), "12");
  await box.press("Enter");
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "copy_text" && args.text === "12"));
  await page.waitForFunction(() => !document.querySelector("#stack.open"));
  assert.equal((await called(page, "search_files")).length, 0, "a sum is not a file name");
  assert.deepEqual(errors, []); await page.close();
});

test("files come after a pause, last, and Ctrl+Enter shows their folder", async () => {
  const { page, box, errors } = await launcher();
  await box.pressSequentially("report", { delay: 15 });
  await page.getByText("Report 2026.pdf").waitFor();
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  assert.deepEqual(await called(page, "search_files"), [{ query: "report" }], "asked once, not per letter");
  assert.equal((await rows(page)).at(-1), "Report 2026.pdf");
  await box.press("ArrowUp");
  await box.press("Control+Enter");
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "open_location" && args.path.endsWith("Report 2026.pdf")));
  assert.deepEqual(errors, []); await page.close();
});

test("actions answer to their name or a common word for them", async () => {
  for (const [word, name, check] of [
    ["lock", "Lock the PC", ["quick_action", { action: "lock" }]],
    ["standby", "Put the PC to sleep", ["quick_action", { action: "sleep" }]],
    ["dnd", "Turn on Do not disturb", ["quick_action", { action: "dnd-on" }]],
    ["mute", "Mute", ["volume_set_state", { percent: 40, muted: true }]],
    ["work", "Profile: Work", ["profile_apply", { name: "Work" }]],
  ]) {
    const { page, box, errors } = await launcher();
    await box.fill(word);
    await page.getByRole("option", { name, exact: false }).first().waitFor();
    assert.equal((await rows(page))[0], name);
    await box.press("Enter");
    await waitForAsyncCondition(page, ([cmd, args]) => window.__calls.some(([c, a]) => c === cmd && Object.entries(args).every(([key, value]) => a[key] === value)), check);
    assert.deepEqual(errors, []); await page.close();
  }
});

test("a focus block starts from here", async () => {
  const { page, box, errors } = await launcher();
  await box.fill("pomodoro");
  assert.equal((await rows(page))[0], "Start focusing");
  await box.press("Enter");
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.endsAt > Date.now());
  assert.deepEqual(errors, []); await page.close();
});
