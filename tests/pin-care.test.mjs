/* Pinned apps follow what is installed: names, moves and uninstalls. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { windowsFor } from "../src/dock/running.js";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, name, path) => ({ id, kind: "app", name, path });
const cider = "shell:AppsFolder\\CiderCollective.Cider_a6qxe093bx5xj!App";
const open = (pinned, findings) => openPage(browser, port, "index.html", {
  cfg: makeConfig({ pinned }),
  initScript: `window.__late = 0; const now = Date.now.bind(Date); Date.now = () => now() + window.__late;
    const later = window.setTimeout; window.setTimeout = (fn, ms, ...rest) => later(fn, ms === 8000 ? 10 : ms, ...rest);
    window.__asked = []; window.__findings = ${JSON.stringify(findings)};
    const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd !== "check_pins") return old(cmd, args);
      window.__asked.push(args.pins.map((p) => p.id));
      return Promise.resolve(window.__findings && window.__findings.filter((f) => args.pins.some((p) => p.id === f.id)));
    };` });
const look = (page) => page.evaluate(async () => {
  const before = window.__asked.length;
  while (!window.__listeners["booki://catalog-changed"]) await new Promise((r) => setTimeout(r, 20));
  for (const cb of window.__listeners["booki://catalog-changed"]) cb({});
  for (let i = 0; i < 100 && window.__asked.length === before; i++) await new Promise((r) => setTimeout(r, 20));
  await new Promise((r) => setTimeout(r, 150));
});
const pins = (page) => page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned);

test("raw names and moved programs are put right, wherever the pin is", async () => {
  const { page, errors } = await open([
    app("c", "CiderCollective.Cider_a6qxe093bx5xj!App", cider),
    { id: "g", kind: "group", name: "Work", children: [app("w", "Godwit", "C:/old/godwit.exe"), app("n", "Notes", "C:/n.exe")] },
  ], [{ id: "c", name: "Cider", gone: false }, { id: "w", path: "C:/new/godwit.exe", gone: false }]);
  await look(page);
  const saved = await pins(page);
  assert.equal(saved[0].name, "Cider");
  assert.equal(saved[1].children[0].path, "C:/new/godwit.exe");
  assert.equal(await page.locator('#dock > [data-id="c"]').getAttribute("aria-label"), "Cider");
  assert.deepEqual(errors, []); await page.close();
});

test("an uninstalled app leaves after a second look, and Undo keeps it for good", async () => {
  const { page, errors } = await open([app("a", "Notes", "C:/n.exe"), app("o", "Orca", "C:/orca.exe"), app("b", "Mail", "C:/m.exe")], [{ id: "o", gone: true }]);
  await look(page);
  assert.equal((await pins(page)).length, 3, "an update can take a program away for a moment");
  await page.evaluate(() => { window.__late = 200000; });
  await look(page);
  assert.deepEqual((await pins(page)).map((p) => p.id), ["a", "b"]);
  await page.getByText("Orca is no longer installed").waitFor();
  await page.locator("#undo-toast").getByRole("button", { name: "Undo", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.length === 3);
  const back = await pins(page);
  assert.deepEqual(back.map((p) => p.id), ["a", "o", "b"]);
  assert.equal(back[1].keep, true);
  await look(page);
  assert.deepEqual(await page.evaluate(() => window.__asked.at(-1)), ["a", "b"], "a kept app is not judged again");
  assert.deepEqual(errors, []); await page.close();
});

test("with the dock tucked away nothing leaves, and Windows is not asked again and again", async () => {
  const { page, errors } = await open([app("a", "Notes", "C:/n.exe"), app("o", "Orca", "C:/orca.exe"), app("b", "Mail", "C:/m.exe")], [{ id: "o", gone: true }]);
  await page.evaluate(() => { const later = window.setTimeout; window.setTimeout = (fn, ms, ...rest) => later(fn, ms === 5000 ? 10 : ms, ...rest); Object.defineProperty(document, "hidden", { configurable: true, get: () => !!window.__tucked }); });
  await look(page);
  await page.evaluate(() => { window.__late = 200000; window.__tucked = true; });
  await look(page);
  const asked = await page.evaluate(() => window.__asked.length);
  await page.waitForTimeout(400);
  assert.equal(await page.evaluate(() => window.__asked.length), asked);
  assert.equal((await pins(page)).length, 3);
  await page.evaluate(() => { window.__tucked = false; });
  await page.getByText("Orca is no longer installed").waitFor();
  assert.equal((await pins(page)).length, 2);
  assert.deepEqual(errors, []); await page.close();
});

test("a whole dock missing at once, or no answer from Windows, removes nothing", async () => {
  const all = Array.from({ length: 6 }, (_, i) => app(`p${i}`, `App ${i}`, `C:/${i}.exe`));
  const { page, errors } = await open(all, all.map(({ id }) => ({ id, gone: true })));
  await look(page); await page.evaluate(() => { window.__late = 200000; }); await look(page);
  assert.equal((await pins(page)).length, 6);
  await page.evaluate(() => { window.__findings = null; }); await look(page);
  assert.equal((await pins(page)).length, 6);
  assert.deepEqual(errors, []); await page.close();
});

test("a Store app is matched to its windows by package, not by title", () => {
  const wins = [
    { hwnd: 1, title: "Now playing", exe: "c:\\program files\\windowsapps\\cidercollective.cider_2.5.0_x64__a6qxe093bx5xj\\cider.exe" },
    { hwnd: 2, title: "Browser", exe: "c:\\apps\\browser.exe" },
  ];
  assert.deepEqual(windowsFor(app("c", "Cider", cider), wins).map((w) => w.hwnd), [1]);
});
