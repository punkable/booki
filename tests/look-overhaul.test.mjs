/* The dock's look, reworked: four styles that differ at a glance, picked
   from Settings or from the dock's own menu, which the notch now opens too,
   and a notch that steps out of the way without leaving half a tab behind. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => {
  await browser.close();
  srv.close();
});

const fire = (page, name, payload = null) => page.evaluate(([name, payload]) => {
  for (const cb of window.__listeners[name] || []) cb({ payload });
}, [name, payload]);
const app = (id, name) => ({ id, kind: "app", name, path: `C:/${id}.exe`, args: [] });
const pins = [app("a", "Alpha"), app("b", "Beta"), app("c", "Gamma")];

test("a playing notch hides completely over a fullscreen app, never cut in half", async () => {
  for (const notchMode of ["attached", "floating", "smart"]) {
    const { page, errors } = await openPage(browser, port, "notch.html", { cfg: makeConfig({ notchVisibility: "auto", notchMode }), viewport: { width: 320, height: 68 } });
    await page.evaluate(() => {
      const real = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = (cmd, args) => cmd === "media_info"
        ? Promise.resolve({ title: "Song", artist: "Band", playing: true, thumb: "" }) : real(cmd, args);
    });
    await fire(page, "booki://media-changed");
    await waitForAsyncCondition(page, () => document.body.classList.contains("live"));
    // The window is shown again: the entrance animation runs, then ends.
    await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
    await fire(page, "booki://screen", "fullscreen");
    await waitForAsyncCondition(page, () => {
      const cs = getComputedStyle(document.querySelector(".notch-pill"));
      return document.body.classList.contains("away") && cs.opacity === "0" && cs.visibility === "hidden";
    });
    assert.deepEqual(errors, [], notchMode);
    await page.close();
  }
});

test("right-clicking the notch asks the dock to open its menu", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", { cfg: makeConfig({}), viewport: { width: 320, height: 68 } });
  await page.evaluate(() => {
    const real = window.__TAURI__.core.invoke;
    window.__asked = [];
    window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd === "notch_reveal_for_menu") { window.__asked.push(cmd); return Promise.resolve(true); }
      return real(cmd, args);
    };
  });
  await page.locator(".notch-pill").click({ button: "right", force: true });
  await waitForAsyncCondition(page, () => window.__asked.length === 1);
  assert.deepEqual(errors, []);
  await page.close();
});

test("the dock menu groups appearance options and the notch opens the same menu", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: pins, surfaceStyle: "glass" }) });
  await page.locator("#dock").waitFor();
  await fire(page, "booki://notch-menu");
  const styles = page.locator("#ctx-menu .menu-styles [role=menuitemradio]");
  await waitForAsyncCondition(page, () => !document.getElementById("ctx-menu").classList.contains("hidden"));
  assert.equal(await styles.count(), 0);
  await page.locator("#ctx-menu").getByRole("menuitem", { name: "Dock style", exact: true }).click();
  assert.equal(await styles.count(), 6);
  assert.equal(await page.locator('#ctx-menu [data-style="glass"]').getAttribute("aria-checked"), "true");

  await page.locator('#ctx-menu [data-style="solid"]').click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).surfaceStyle === "solid");
  assert.equal(await page.evaluate(() => document.body.classList.contains("look-solid")), true);
  assert.deepEqual(errors, []);
  await page.close();
});

test("no background leaves the icons alone, and gives the widgets their own", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [...pins, { id: "wclock", kind: "widget", widget: "clock" }], surfaceStyle: "none" }) });
  await page.locator("body.look-none").waitFor();
  const seen = await page.locator(".dock").evaluate((el) => {
    el.style.transition = "none";
    const card = el.querySelector(".w-card"); card.style.transition = "none";
    return { bar: getComputedStyle(el).backgroundColor, card: getComputedStyle(card).backgroundColor };
  });
  assert.match(seen.bar, /\/ 0\)|rgba\(.*, 0\)|transparent/, seen.bar);
  assert.ok(Number(seen.card.match(/\/ ([\d.]+)/)?.[1]) >= 0.6, seen.card);
  assert.deepEqual(errors, []);
  await page.close();
});
