/* What Booki does by itself is written down, and what it learns is offered. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { readFileSync } from "node:fs";
import { canonicalPins, putBack } from "../src/pins.js";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, name, path = `C:/${id}.exe`) => ({ id, kind: "app", name, path });
const suggestion = { program: "teams.exe", name: "Teams", path: "C:/teams.exe", after: "Outlook" };
const bridge = (body) => `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]); ${body} return real(cmd, args); }; }`;
const go = (page, name) => page.getByRole("navigation").getByRole("button", { name, exact: true }).click();

// Where a pin was, as Rust writes it down (pin_care.rs).
function placeOf(pinned, id) {
  for (const [index, item] of pinned.entries()) {
    if (item.id === id) return { pin: item, groupId: null, index };
    const at = (item.children || []).findIndex((child) => child.id === id);
    if (at >= 0) return { pin: item.children[at], groupId: item.id, index: at };
  }
  return null;
}

test("pins go back where they were, in their group or on the bar", () => {
  const before = [app("a", "A"), { id: "g", kind: "group", name: "G", children: [app("x", "X"), app("y", "Y")] }, app("b", "B"), app("c", "C")];
  const places = ["y", "b", "c"].map((id) => placeOf(before, id));
  const after = [before[0], { ...before[1], children: [before[1].children[0]] }];
  const back = putBack(after, places);
  assert.deepEqual(back.map((pin) => pin.id), ["a", "g", "b", "c"]);
  assert.deepEqual(back[1].children.map((pin) => [pin.id, !!pin.keep]), [["x", false], ["y", true]]);
  assert.equal(putBack(back, places).length, 4, "twice is once");
  assert.deepEqual(putBack([app("a", "A")], [places[0]]).map((pin) => pin.id), ["a", "y"], "its group is gone: onto the bar");
});

test("Settings forgets no field of a pin that Rust keeps", () => {
  const struct = readFileSync(new URL("../src-tauri/src/config.rs", import.meta.url), "utf8").match(/pub struct PinnedApp \{([\s\S]*?)\n\}/)[1];
  const fields = [...struct.matchAll(/^ {4}pub (\w+):/gm)].map((match) => match[1]);
  const [kept] = canonicalPins([Object.fromEntries(fields.map((name) => [name, name === "children" ? [] : "x"]))]);
  assert.ok(fields.length > 10);
  assert.deepEqual(fields.filter((name) => !(name in kept)), []);
});

test("Notices lists what left the dock and puts it back", async () => {
  const pins = [app("a", "Notes"), app("b", "Mail")];
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned: pins }), viewport: { width: 1100, height: 800 },
    initScript: `window.__activity = [{ id: 5, at: Date.now(), kind: "gone", names: ["Orca"], detail: "", undone: false, pins: [{ pin: ${JSON.stringify(app("o", "Orca"))}, groupId: null, index: 1 }] }];` + bridge("") });
  await go(page, "Notices");
  await page.getByText("Taken off the dock: Orca").waitFor();
  await page.getByRole("button", { name: "Put back on dock", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.map((pin) => pin.id).join() === "a,o,b");
  assert.equal((await page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned))[1].keep, true, "and it is not taken away again");
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd, args]) => cmd === "activity_undone" && args.id === 5));
  await page.getByText("Devices connecting or disconnecting").click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).notices?.devices === false);
  assert.deepEqual(errors, []); await page.close();
});

test("the next app waits at the end of the bar, says why and can be sent away", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [app("a", "Notes"), app("b", "Mail")] }), viewport: { width: 700, height: 420 },
    initScript: bridge(`if (cmd === "suggestion") return Promise.resolve(${JSON.stringify(suggestion)});`) });
  const tile = page.locator("#dock > .tile.suggested");
  await tile.waitFor();
  assert.equal(await tile.getAttribute("aria-label"), "Teams · You usually open it after Outlook");
  assert.equal((await page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned)).length, 2, "it is not a pin");
  await tile.click();
  assert.equal(await page.evaluate(() => window.__calls.find(([cmd]) => cmd === "launch_app")[1].path), "C:/teams.exe");
  await tile.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Do not suggest it again", exact: true }).click();
  assert.ok(await page.evaluate(() => window.__calls.some(([cmd, args]) => cmd === "suggestion_dismiss" && args.program === "teams.exe")));
  // Rust has nothing to offer now. The bar waits until the pointer leaves.
  await page.mouse.move(5, 5);
  await page.evaluate(() => { for (const cb of window.__listeners["booki://suggestion-changed"]) cb({ payload: null }); window.__TAURI__.core.invoke = ((old) => (cmd, args) => (cmd === "suggestion" ? Promise.resolve(null) : old(cmd, args)))(window.__TAURI__.core.invoke); for (const cb of window.__listeners["booki://suggestion-changed"]) cb({ payload: null }); });
  await tile.waitFor({ state: "detached" });
  assert.deepEqual(errors, []); await page.close();
});

test("Learning tells what it knows and forgets only after asking twice", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({}), viewport: { width: 1100, height: 900 },
    initScript: bridge(`if (cmd === "learned") return Promise.resolve({ days: 9, hours: [["Outlook", "C:/o.exe", 9]], pairs: [["Outlook", "Teams", "C:/t.exe"]], dismissed: 0 });`) });
  await go(page, "Learning");
  await page.getByText("You usually open it after Outlook").waitFor();
  const forget = page.locator('[data-setting-label="Forget what it learned"] button');
  await forget.click();
  assert.equal(await page.evaluate(() => window.__calls.some(([cmd]) => cmd === "clear_app_usage")), false);
  await forget.click();
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "clear_app_usage"));
  await page.getByRole("switch", { name: "Suggest the next app", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).suggestNext === false);
  await page.getByRole("switch", { name: "Learn from how I use this PC", exact: true }).click();
  await page.getByText("What it knows about you").waitFor({ state: "detached" });
  assert.deepEqual(errors, []); await page.close();
});
