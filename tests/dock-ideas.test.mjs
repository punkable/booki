/* The launcher learns, and Home offers a few ideas from how the dock is used. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { launcherResults } from "../src/dock/launcher.js";
import { remember } from "../src/dock/launcher-memory.js";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

test("what someone opens after a letter comes first the next time", () => {
  const pinned = [{ kind: "app", name: "Chrome", path: "C:/chrome.exe" }];
  const installed = [{ items: [{ name: "Visual Studio Code", path: "C:/code.exe" }, { name: "Calculator", path: "C:/calc.exe" }] }];
  const first = (picks, q) => launcherResults({ pinned, installed, picks }, q)[0].name;
  assert.equal(first({}, "c"), "Chrome");
  let picks = {};
  for (let i = 0; i < 3; i++) picks = remember(picks, "co", "c:/code.exe");
  assert.equal(first(picks, "co"), "Visual Studio Code");
  for (let i = 0; i < 3; i++) picks = remember(picks, "co", "c:/code.exe");
  assert.equal(first(picks, "c"), "Visual Studio Code", "its beginning learns it too, slower");
  for (let i = 0; i < 6; i++) picks = remember(picks, "c", "c:/calc.exe");
  assert.equal(first(picks, "c"), "Calculator", "a new habit replaces the old one");
  for (let i = 0; i < 400; i++) picks = remember(picks, `q${i}`, "c:/x.exe");
  assert.ok(Object.keys(picks).length <= 300);
  assert.equal(remember({}, "a", "w:12").a, undefined, "a window is not a habit");
});

test("Home offers to add, tidy and group, undoes it, and remembers a no", async () => {
  const app = (id, name) => ({ id, kind: "app", name, path: `C:/${id}.exe` });
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned: [app("a", "Code"), app("b", "Mail"), app("c", "Terminal"), app("d", "Old")] }),
    initScript: `const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(c,a)=>c==="dock_ideas"?Promise.resolve({add:[{name:"Figma",path:"C:/figma.exe",runs:40,focus_ms:9}],unused:[["d",45]],group:["a","c"]}):old(c,a);` });
  page.setDefaultTimeout(6000);
  const card = page.locator(".home-ideas");
  await card.getByRole("button", { name: "Create group", exact: true }).click();
  const pins = () => page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned.map((p) => p.kind === "group" ? p.children.map((c) => c.name) : p.name));
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.length === 3);
  assert.deepEqual(await pins(), [["Code", "Terminal"], "Mail", "Old"]);
  await card.getByRole("button", { name: "Undo", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.length === 4);
  await card.getByRole("button", { name: /^Do not suggest this again: You usually/ }).click();
  assert.equal(await card.getByRole("button", { name: "Create group", exact: true }).count(), 0);
  await card.getByRole("button", { name: "Add", exact: true }).click();
  await card.getByRole("button", { name: "Remove", exact: true }).click();
  await waitForAsyncCondition(page, async () => { const now = (await window.__TAURI__.core.invoke("get_config")).pinned; return now.at(-1).name === "Figma" && now.length === 4; });
  assert.deepEqual(await pins(), ["Code", "Mail", "Terminal", "Figma"]);
  assert.match(await card.innerText(), /Removed from the dock: Old/);
  assert.deepEqual(errors, []); await page.close();
});
