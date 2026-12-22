/* Small decisions about handling the dock: restyling with the wheel, dropping
   what is already pinned, and the Spring motion. */
import test from "node:test";
import assert from "node:assert/strict";
import { springStep } from "../src/dock/spring.js";
import { findSamePin, insertPins } from "../src/pins.js";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, path = `C:\\Apps\\${id}.exe`) => ({ id, kind: "app", name: id, path, args: [] });

test("Spring goes a little past its target once, then rests on it", () => {
  let state = { value: 0, velocity: 0 }, peak = 0;
  for (let i = 0; i < 120; i++) { state = springStep(state, 1, 1 / 60); peak = Math.max(peak, state.value); }
  assert.ok(peak > 1.03 && peak < 1.35, `peak ${peak}`);
  assert.ok(Math.abs(state.value - 1) < 0.002);
});

test("Spring moves the same at 60 and 144 Hz", () => {
  const after = (hz) => { let s = { value: 0, velocity: 0 }; for (let i = 0; i < hz / 4; i++) s = springStep(s, 1, 1 / hz); return s.value; };
  assert.ok(Math.abs(after(60) - after(144)) < 0.05);
});

test("dropping a pinned app moves it, also out of a group", () => {
  const items = [app("a"), app("b"), { id: "g", kind: "group", name: "G", children: [app("c")] }];
  assert.equal(findSamePin(items, "c:/apps/C.EXE").id, "c");
  assert.equal(findSamePin([{ ...app("a"), args: ["--profile"] }], "C:\\Apps\\a.exe"), null, "one with arguments is another shortcut");
  assert.deepEqual(insertPins(items, [items[0]], 2).map((p) => p.id), ["b", "a", "g"]);
  const out = insertPins(items, [app("c")], 0);
  assert.deepEqual(out.map((p) => p.id), ["c", "a", "b", "g"]);
  assert.deepEqual(out[3].children, []);
});

test("the wheel restyles a widget only with Ctrl", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [{ id: "clock", kind: "widget", widget: "clock", style: {} }] }) });
  const style = () => page.evaluate(async () => JSON.stringify((await window.__TAURI__.core.invoke("get_config")).pinned[0].style));
  const before = await style();
  const tile = page.locator('.tile[data-id="clock"]');
  await tile.dispatchEvent("wheel", { deltaY: 100, bubbles: true });
  await page.waitForTimeout(900);
  assert.equal(await style(), before);
  await tile.dispatchEvent("wheel", { deltaY: 100, ctrlKey: true, bubbles: true });
  await waitForAsyncCondition(page, async (was) => JSON.stringify((await window.__TAURI__.core.invoke("get_config")).pinned[0].style) !== was, before);
  assert.deepEqual(errors, []); await page.close();
});
