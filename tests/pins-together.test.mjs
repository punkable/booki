/* Settings changed the pins while the dock was saving its own edit: the dock
   says what it started from, and shows what Rust made of both. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });
const app = (id) => ({ id, kind: "app", name: id, path: `C:/${id}.exe` });

test("the dock sends what it started from and adopts the joined pins", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: ["a", "b", "c"].map(app) }), viewport: { width: 700, height: 420 },
    initScript: `{ const real = window.__TAURI__.core.invoke; window.__saves = []; window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd !== "save_config" || !args.patch?.pinned) return real(cmd, args);
      window.__saves.push(structuredClone(args));
      if (args.patch.pinned.length !== 2) return real(cmd, args);
      // What Rust answers when Settings had added "n".
      return real(cmd, { patch: { ...args.patch, pinned: [...args.patch.pinned, ${JSON.stringify(app("n"))}] } });
    }; }` });
  const tile = page.locator('#dock > [data-id="b"]');
  await tile.click({ button: "right" });
  await page.getByRole("menuitem", { name: /Remove/ }).first().click();
  await waitForAsyncCondition(page, () => window.__saves.some((save) => save.patch.pinned.length === 2));
  const save = await page.evaluate(() => window.__saves.find((one) => one.patch.pinned.length === 2));
  assert.deepEqual(save.base.pinned.map((pin) => pin.id), ["a", "b", "c"]);
  assert.deepEqual(save.patch.pinned.map((pin) => pin.id), ["a", "c"]);
  await page.locator('#dock > [data-id="n"]').waitFor();
  assert.deepEqual(await page.locator("#dock > [data-id]").evaluateAll((els) => els.map((el) => el.dataset.id)), ["a", "c", "n"]);
  assert.deepEqual(errors, []); await page.close();
});
