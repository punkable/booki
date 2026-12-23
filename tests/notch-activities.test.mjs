/* What the notch shows while something goes on: downloads, the microphone and
   the camera, and files left on it. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const bridge = `{ const real = window.__TAURI__.core.invoke; window.__calls = []; window.__tray = [];
  window.__TAURI__.core.invoke = (cmd, args) => { window.__calls.push([cmd, args]);
    if (cmd === "media_info") return Promise.resolve(null);
    if (cmd === "tray_files") return Promise.resolve(window.__tray);
    if (cmd === "tray_add") { window.__tray = [...args.paths.map((path) => ({ path, name: path.split("/").pop(), folder: false })), ...window.__tray]; return Promise.resolve(window.__tray); }
    if (cmd === "tray_remove") { window.__tray = window.__tray.filter((file) => !args.paths.includes(file.path)); return Promise.resolve(window.__tray); }
    return real(cmd, args); }; }`;
const open = (cfg = {}) => openPage(browser, port, "notch.html", { cfg: makeConfig({ notchMode: "floating", edge: "bottom", notchVisibility: "always", ...cfg, notchLive: { hoverPreview: true, ...cfg.notchLive } }), viewport: { width: 320, height: 112 }, initScript: bridge });
const send = (page, name, payload) => page.evaluate(([name, payload]) => { for (const cb of window.__listeners[name] || []) cb({ payload }); }, [name, payload]);
const kind = (page) => page.evaluate(() => [...document.body.classList].find((c) => c.startsWith("act-")) || "");
const text = (page, id) => page.locator(id).textContent();
const called = (page, name) => page.evaluate((name) => window.__calls.filter(([cmd]) => cmd === name).map(([, args]) => args), name);
const hover = async (page) => { await page.hover("#notch-pill"); await page.waitForFunction(() => document.body.classList.contains("card") && document.getElementById("notch-pill").offsetWidth === 336); };

test("a download shows how far it is, can be cancelled, and leaves when done", async () => {
  const { page, errors } = await open();
  await send(page, "plugin-download", { id: "job", state: "start", percent: 0, title: "" });
  await send(page, "plugin-download", { id: "job", state: "progress", percent: 42.4, title: "A film" });
  assert.equal(await kind(page), "act-download");
  assert.equal(await text(page, "#nl-text"), "42%");
  await hover(page);
  assert.equal(await text(page, "#nc-title"), "A film");
  await page.locator("#nc-play").click();
  assert.deepEqual(await called(page, "plugin_cancel_download"), [{ id: "job" }]);
  assert.equal((await called(page, "notch_reveal")).length, 0, "the button does not also open the dock");
  await send(page, "plugin-download", { id: "job", state: "progress", percent: -1, title: "" });
  assert.equal(await text(page, "#nl-text"), "…");
  await send(page, "plugin-download", { id: "job", state: "done", percent: 100, title: "", path: "C:/film.mp4" });
  assert.equal(await kind(page), "");
  assert.deepEqual(errors, []); await page.close();
});

test("an app that starts using the microphone is named, then stays as a dot", async () => {
  const { page, errors } = await open();
  await send(page, "booki://capture-use-changed", { microphone: ["Discord"], camera: [] });
  assert.equal(await kind(page), "act-capture");
  assert.equal(await text(page, "#nl-text"), "Discord");
  await page.waitForFunction(() => !document.body.classList.contains("act-capture"), null, { timeout: 5000 });
  const dot = page.locator(".notch-capture");
  assert.equal(await dot.isVisible(), true);
  await hover(page);
  assert.equal(await text(page, "#nc-title"), "Discord");
  assert.equal(await text(page, "#nc-sub"), "Using the microphone");
  // Only the newcomer is named.
  await send(page, "booki://capture-use-changed", { microphone: ["Discord"], camera: ["Zoom"] });
  assert.equal(await text(page, "#nl-text"), "Zoom");
  await send(page, "booki://capture-use-changed", { microphone: [], camera: [] });
  assert.equal(await dot.isVisible(), false);
  await page.waitForFunction(() => !document.body.classList.contains("card"));
  assert.deepEqual(errors, []); await page.close();
});

test("each of them can be turned off", async () => {
  const { page, errors } = await open({ notchLive: { download: false, capture: false, tray: false } });
  await send(page, "plugin-download", { id: "job", state: "progress", percent: 42, title: "A film" });
  await send(page, "booki://capture-use-changed", { microphone: ["Discord"], camera: [] });
  await send(page, "booki://tray-changed", [{ path: "C:/a.txt", name: "a.txt", folder: false }]);
  assert.equal(await kind(page), "");
  assert.equal(await page.locator(".notch-capture").isVisible(), false);
  // Files dragged over it then go to the dock, as before.
  await send(page, "tauri://drag-enter", { position: { x: 20, y: 90 } });
  assert.equal((await called(page, "notch_reveal")).length, 1);
  assert.deepEqual(errors, []); await page.close();
});

test("files dropped on the notch wait there, open, and leave", async () => {
  const { page, errors } = await open();
  await send(page, "tauri://drag-enter", { position: { x: 60, y: 90 } });
  assert.equal(await page.evaluate(() => document.body.classList.contains("dropping")), true);
  assert.equal(await page.locator("#nd-keep.is-over").count(), 1);
  await send(page, "tauri://drag-drop", { paths: ["C:/a.txt", "C:/b.txt"], position: { x: 60, y: 90 } });
  await page.waitForFunction(() => document.body.classList.contains("act-tray"));
  assert.equal(await text(page, "#nl-text"), "2");
  assert.deepEqual(await called(page, "notch_room"), [{ height: 48 }], "the window makes room for the files once");
  await page.waitForTimeout(450);
  await page.mouse.move(2, 2);
  await hover(page);
  assert.deepEqual(await page.locator(".nc-file").evaluateAll((all) => all.map((el) => el.title)), ["a.txt", "b.txt"]);
  await page.getByRole("button", { name: "a.txt", exact: true }).click();
  assert.equal((await called(page, "launch_app"))[0].path, "C:/a.txt");
  assert.equal((await called(page, "notch_reveal")).length, 0);
  await page.getByRole("button", { name: "b.txt", exact: true }).press("Delete");
  await waitForAsyncCondition(page, () => document.querySelectorAll(".nc-file").length === 1);
  await page.getByRole("button", { name: "Empty the tray", exact: true }).click();
  await page.waitForFunction(() => !document.body.classList.contains("act-tray") && !document.body.classList.contains("card"));
  assert.deepEqual((await called(page, "notch_room")).at(-1), { height: 0 });
  assert.deepEqual(errors, []); await page.close();
});

test("holding files over the dock side brings the dock out", async () => {
  const { page, errors } = await open();
  await send(page, "tauri://drag-enter", { position: { x: 60, y: 90 } });
  await page.waitForFunction(() => document.getElementById("notch-pill").offsetWidth === 336);
  await send(page, "tauri://drag-over", { position: { x: 280, y: 90 } });
  await waitForAsyncCondition(page, () => window.__calls.some(([cmd]) => cmd === "notch_reveal"));
  assert.equal(await page.evaluate(() => document.body.classList.contains("dropping")), false);
  assert.equal((await called(page, "tray_add")).length, 0);
  assert.deepEqual(errors, []); await page.close();
});

const song = (playing) => ({ title: "Long song", artist: "Someone", playing, art_id: "", position_ms: 60000, duration_ms: 900000, can_seek: true, source: "" });

test("a song paused after minutes without news stays in the card", async () => {
  const { page, errors } = await open({ notchMusic: "playing" });
  await page.clock.install();
  await send(page, "booki://media-changed", { media: song(true) });
  await page.waitForFunction(() => document.body.classList.contains("act-media"));
  await page.clock.fastForward(5 * 60000); // nothing is announced while it plays on
  await send(page, "booki://media-changed", { media: song(false) });
  await page.hover("#notch-pill"); await page.clock.runFor(1000);
  assert.equal(await text(page, "#nc-title"), "Long song");
  assert.deepEqual(errors, []); await page.close();
});

test("the pause button shows the player's answer, not its opposite", async () => {
  const { page, errors } = await open({ notchMusic: "playing" });
  await send(page, "booki://media-changed", { media: song(true) });
  await hover(page);
  const label = () => page.evaluate(() => document.getElementById("nc-play").innerHTML);
  const playing = await label();
  // The player answers before the command returns.
  await page.evaluate((paused) => { const real = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (cmd, args) => {
    if (cmd !== "media_toggle") return real(cmd, args);
    for (const cb of window.__listeners["booki://media-changed"]) cb({ payload: { media: paused } });
    await new Promise((resolve) => setTimeout(resolve, 60)); return true; }; }, song(false));
  await page.locator("#nc-play").click(); await page.waitForTimeout(250);
  assert.notEqual(await label(), playing, "it offers to play again");
  assert.deepEqual(errors, []); await page.close();
});

test("a message takes the place of an open card", async () => {
  const { page, errors } = await open({ notchMusic: "playing" });
  await send(page, "booki://media-changed", { media: song(true) });
  await hover(page);
  await send(page, "booki://notch-toast", { title: "Saved", detail: "" });
  await page.waitForFunction(() => document.body.classList.contains("toast") && !document.body.classList.contains("card"));
  assert.deepEqual(errors, []); await page.close();
});
