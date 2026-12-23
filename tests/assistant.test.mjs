/* The assistant proposes, the person decides, and nothing leaves by itself. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { pinChanges } from "../src/settings/assistant-changes.js";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, name = id) => ({ id, kind: "app", name, path: `C:/${id}.exe` });
const group = (id, name, children) => ({ id, kind: "group", name, path: "", children });
const pins = [app("a", "Mail"), app("b", "Steam"), app("c", "Notes")];
const MODELS = [{ id: "glm", name: "GLM", global: false }, { id: "deepseek-v4-pro", name: "DeepSeek V4 Pro", global: true }];
const setup = (extra = "") => `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__key = ${extra.includes("NO_KEY") ? "false" : "true"};
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, structuredClone(args)]);
    if (cmd === "assistant_status") return Promise.resolve({ hasKey: window.__key });
    if (cmd === "assistant_key") { if (args.key === "bad") return Promise.reject("key"); window.__key = !!args.key; return Promise.resolve([{ label: "5h", percent: 12, resets_at: 0 }]); }
    if (cmd === "assistant_quota") return Promise.resolve([{ label: "5h", percent: 30, resets_at: 0 }, { label: "week", percent: 95, resets_at: 0 }]);
    if (cmd === "assistant_models") return Promise.resolve(${JSON.stringify(MODELS)});
    if (cmd === "assistant_sends") return Promise.resolve({ dock: [{ id: "p1", name: "Mail" }] });
    if (cmd === "assistant_ask") return window.__answer ? window.__answer(args.question) : Promise.reject("offline");
    return real(cmd, args); }; }`;
const open = async (extra = "", cfg = {}) => {
  const opened = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned: pins, theme: "light", ...cfg }), viewport: { width: 1100, height: 900 }, initScript: setup(extra) });
  await opened.page.getByRole("navigation").getByRole("button", { name: "Assistant", exact: true }).click();
  return opened;
};
const config = (page) => page.evaluate(() => window.__TAURI__.core.invoke("get_config"));

test("a proposal is told by what comes, goes and moves", () => {
  const before = [app("a"), app("b"), group("g", "Work", [app("x"), app("y")])];
  const after = [app("n"), group("g", "Office", [app("x"), app("a")]), app("y")];
  const brief = pinChanges(before, after).map(({ kind, pins: found, to }) => [kind, found.map((pin) => pin.id).join(), to?.name || ""]);
  assert.deepEqual(brief, [["add", "n", ""], ["remove", "b", ""], ["group", "a", "Office"], ["out", "y", ""], ["rename", "g", "Office"]]);
  assert.deepEqual(pinChanges(before, before), []);
  assert.deepEqual(pinChanges([app("a"), app("b")], [app("b"), app("a")]).map((change) => change.kind), ["order"]);
});

test("without a key nothing is asked of OpenCode, and a wrong one is not kept", async () => {
  const { page, errors } = await open("NO_KEY");
  const field = page.getByRole("textbox", { name: "OpenCode key" }).or(page.locator('input[type="password"]')).first();
  await field.fill("bad");
  assert.equal(await field.getAttribute("type"), "password");
  await page.getByRole("button", { name: "Connect", exact: true }).click();
  await page.getByText("OpenCode does not recognise the key.").waitFor();
  assert.deepEqual(await page.evaluate(() => window.__calls.map(([cmd]) => cmd).filter((cmd) => cmd.startsWith("assistant_"))), ["assistant_status", "assistant_key"]);
  await field.fill("good");
  await page.getByRole("button", { name: "Connect", exact: true }).click();
  await page.getByRole("textbox", { name: "Your request" }).waitFor();
  const saved = JSON.stringify(await config(page));
  assert.ok(!saved.includes("good"), "the key is not part of the settings");
  assert.deepEqual(errors, []); await page.close();
});

test("the dock changes only when it is accepted, and can be undone", async () => {
  const { page, errors } = await open();
  await page.evaluate((next) => { window.__answer = () => Promise.resolve({ say: "Mail goes last.", pinned: next, settings: { theme: "dark" } }); }, [pins[1], pins[2], pins[0], app("n", "Music")]);
  await page.getByRole("button", { name: "Tidy my dock", exact: true }).click();
  await page.getByText("Mail goes last.").waitFor();
  assert.deepEqual(await page.locator(".assist-changes li").allTextContents(), ["Add: Music", "Change the order", "Light or dark: Dark"]);
  assert.equal((await config(page)).pinned.length, 3);
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "light", "a preview is only a preview");
  // Leaving the page does not lose it.
  await page.getByRole("navigation").getByRole("button", { name: "Dock", exact: true }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Assistant", exact: true }).click();
  // Going on from what is proposed.
  await page.getByRole("textbox", { name: "Your request" }).fill("and Notes first");
  await page.keyboard.press("Enter");
  await waitForAsyncCondition(page, () => window.__calls.filter(([cmd]) => cmd === "assistant_ask").length === 2);
  const [, { question }] = await page.evaluate(() => window.__calls.filter(([cmd]) => cmd === "assistant_ask")[1]);
  assert.equal(question.draft.length, 4);
  assert.deepEqual(question.before.map((line) => line.mine), [false, true]);
  assert.match(question.session, /^[0-9a-f]{32}$/);
  await page.getByRole("button", { name: "Apply", exact: true }).click();
  await waitForAsyncCondition(page, async () => { const now = await window.__TAURI__.core.invoke("get_config"); return now.pinned.map((pin) => pin.id).join() === "b,c,a,n" && now.theme === "dark"; });
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await waitForAsyncCondition(page, async () => { const now = await window.__TAURI__.core.invoke("get_config"); return now.pinned.map((pin) => pin.id).join() === "a,b,c" && now.theme === "light"; });
  assert.deepEqual(errors, []); await page.close();
});

test("a failure says what to do, keeps the request and changes nothing", async () => {
  const { page, errors } = await open();
  const box = page.getByRole("textbox", { name: "Your request" });
  for (const [word, says] of [["limit", /reached your plan's limit/], ["region", /Choose “Global” in OpenCode/], ["anything else", /Could not reach OpenCode/]]) {
    await page.evaluate((reason) => { window.__answer = () => Promise.reject(reason); }, word);
    await box.fill("tidy it"); await page.getByRole("button", { name: "Ask", exact: true }).click();
    await page.getByRole("alert").filter({ hasText: says }).waitFor();
    assert.equal(await box.inputValue(), "tidy it");
  }
  // An answer that comes after giving up is not shown.
  await page.evaluate((next) => { window.__answer = () => new Promise((done) => { window.__late = () => done({ say: "Too late", pinned: next, settings: {} }); }); }, [pins[0]]);
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.evaluate(() => window.__late());
  await page.waitForTimeout(150);
  assert.equal(await page.getByText("Too late").count(), 0);
  assert.equal((await config(page)).pinned.length, 3);
  assert.deepEqual(errors, []); await page.close();
});

test("models from far away are out of the list until a warning is accepted", async () => {
  const { page, errors } = await open();
  const models = () => page.locator('[data-setting-label="Model"] select option').allTextContents();
  await page.locator('[data-setting-label="Model"]').waitFor();
  assert.deepEqual(await models(), ["Automatic · GLM", "GLM"]);
  const allow = page.getByRole("switch", { name: "Allow models outside Europe and the US", exact: true });
  await allow.click();
  await page.getByText("They are processed in other regions").waitFor();
  assert.equal((await config(page)).assistantGlobal, undefined, "the switch alone is not a yes");
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await allow.click();
  await page.getByRole("button", { name: "Allow", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).assistantGlobal === true);
  assert.deepEqual(await models(), ["Automatic · GLM", "GLM", "DeepSeek V4 Pro · outside Europe and the US"]);
  await page.evaluate(async () => { const cfg = await window.__TAURI__.core.invoke("get_config"); await window.__TAURI__.core.invoke("save_config", { config: { ...cfg, assistantModel: "deepseek-v4-pro" } }); for (const cb of window.__listeners["booki://config-changed"] || []) cb({}); });
  await page.waitForTimeout(200);
  await allow.click();
  await waitForAsyncCondition(page, async () => { const now = await window.__TAURI__.core.invoke("get_config"); return now.assistantGlobal === false && !now.assistantModel; });
  // And what goes out can be read.
  await page.getByRole("button", { name: /See what is sent/ }).click();
  await page.locator(".assist-sends").getByText('"Mail"').waitFor();
  assert.deepEqual(errors, []); await page.close();
});
