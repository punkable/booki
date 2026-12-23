/* Blip and Hex: programs people already have that Booki works with; and the
   sensors and the plugins page, which belong with them. */
import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const app = (id, name, path) => ({ id, kind: "app", name, path, args: [] });
const mic = { id: "mic", kind: "action", action: "dictate", name: "", path: "", args: [] };
/** `answers` are functions of the arguments, by command. */
const backend = (answers) => `{ window.__asked = []; const answers = { ${Object.entries(answers).map(([cmd, fn]) => `${cmd}: ${fn}`).join(", ")} };
  const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (cmd, args = {}) => {
    if (!answers[cmd]) return old(cmd, args);
    window.__asked.push([cmd, args]);
    try { return Promise.resolve(answers[cmd](args)); } catch (error) { return Promise.reject(error); } }; }`;
const HERE = `(a) => ({ installed: true, path: "C:/apps/" + a.id + ".exe" })`;
const asked = (page, cmd) => page.evaluate((cmd) => window.__asked.filter(([name]) => name === cmd).map(([, args]) => args), cmd);
const emit = (page, name, payload) => page.evaluate(([name, payload]) => { for (const cb of window.__listeners[name] || []) cb({ payload }); }, [name, payload]);
const dropOn = async (page, id, paths) => {
  const box = await page.locator(`#dock > [data-id="${id}"]`).boundingBox();
  const position = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await emit(page, "tauri://drag-enter", { paths, position });
  await emit(page, "tauri://drag-over", { position });
  return () => emit(page, "tauri://drag-drop", { paths, position });
};

test("files dropped on Blip are sent, not opened with it, and its list of people is asked here", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [app("blip", "Blip", "C:/apps/Blip.exe"), app("mail", "Mail", "C:/mail.exe")] }),
    initScript: backend({ partner_status: HERE, blip_send: `(a) => a.choice ? "done" : { choose: ["Ana", "My phone"] }`, launch_app: `() => null` }),
  });
  await page.evaluate(() => window.__TAURI__.core.invoke("partner_status", { id: "blip" }));
  await dropOn(page, "blip", ["C:/a.pdf"]); // the first look at the menu asks whether it is here
  await page.waitForTimeout(150);
  const drop = await dropOn(page, "blip", ["C:/a.pdf"]);
  assert.equal(await page.locator(".drop-hint.show").textContent(), "Send with Blip");
  await drop();
  await page.getByRole("menuitem", { name: "My phone", exact: true }).click();
  await waitForAsyncCondition(page, () => window.__asked.filter(([cmd]) => cmd === "blip_send").length === 2);
  assert.deepEqual(await asked(page, "blip_send"), [{ paths: ["C:/a.pdf"], choice: null }, { paths: ["C:/a.pdf"], choice: "My phone" }]);
  assert.deepEqual(await asked(page, "launch_app"), [], "nothing was opened with Blip");
  assert.deepEqual(errors, []); await page.close();
});

test("when Blip cannot take the files the dock says so and offers to open it", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [{ id: "f", kind: "folder", name: "Trip", path: "C:/Trip" }] }),
    initScript: backend({ partner_status: HERE, blip_send: `() => "missing"`, launch_app: `() => null` }),
  });
  await page.locator('#dock > [data-id="f"]').click({ button: "right" });
  await page.keyboard.press("Escape");
  await page.locator('#dock > [data-id="f"]').click({ button: "right" });
  await page.getByRole("menuitem", { name: "Send with Blip", exact: true }).click();
  await page.locator("#undo-toast").getByRole("button", { name: "Open Blip" }).click();
  await waitForAsyncCondition(page, () => window.__asked.some(([cmd]) => cmd === "launch_app"));
  assert.deepEqual((await asked(page, "launch_app"))[0].path, "C:/apps/blip.exe");
  assert.deepEqual(errors, []); await page.close();
});

test("the microphone starts Hex, lights up while it listens and says when it cannot", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [mic, app("mail", "Mail", "C:/mail.exe")] }),
    initScript: backend({ partner_status: HERE, capture_use: `() => ({ microphone: [], camera: [] })`, dictate: `() => { if (window.__refuse) throw "Hex refused"; return null; }` }),
  });
  const tile = page.locator('#dock > [data-id="mic"]');
  assert.equal(await tile.getAttribute("aria-label"), "Dictate");
  await tile.click();
  await waitForAsyncCondition(page, () => window.__asked.some(([cmd]) => cmd === "dictate"));
  // Another program's microphone is not Hex.
  await emit(page, "booki://capture-use-changed", { microphone: ["Discord"], camera: [] });
  assert.equal(await page.locator(".is-listening").count(), 0);
  await emit(page, "booki://capture-use-changed", { microphone: ["Hex"], camera: [] });
  await page.locator('[data-id="mic"].is-listening').waitFor();
  assert.match(await tile.getAttribute("aria-label"), /Listening/);
  await emit(page, "booki://capture-use-changed", { microphone: [], camera: [] });
  assert.equal(await page.locator(".is-listening").count(), 0);
  await page.evaluate(() => { window.__refuse = true; });
  await tile.click();
  await page.locator("#undo-toast").getByRole("button", { name: "Open Hex" }).waitFor();
  assert.deepEqual(errors, []); await page.close();
});

test("the notch hands its files to the dock to send them", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", {
    cfg: makeConfig({ notchVisibility: "always", notchMode: "floating", pinned: [] }), viewport: { width: 420, height: 180 },
    initScript: backend({ partner_status: HERE, tray_files: `() => [{ path: "C:/a.pdf", name: "a.pdf", folder: false }]` }) + `window.__sent = []; { const old = window.__TAURI__.event.emit; window.__TAURI__.event.emit = (name, payload) => { window.__sent.push([name, payload]); return old?.(name, payload); }; }`,
  });
  const send = page.locator(".nc-files-send");
  await send.waitFor({ state: "attached" });
  await send.evaluate((button) => button.click());
  assert.deepEqual((await page.evaluate(() => window.__sent)).filter(([name]) => name === "booki://send-files"), [["booki://send-files", { paths: ["C:/a.pdf"] }]]);
  assert.deepEqual(errors, []); await page.close();
});

test("sensors are one button away and then read like the other cards", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [{ id: "sys", kind: "widget", widget: "system", style: {} }] }),
    initScript: backend({ plugin_status: `() => ({ installed: true, version: "0.9.6" })`, sensors: `() => window.__on || null`,
      sensors_start: `() => (window.__on = [{ name: "Ryzen 7", part: "cpu", celsius: 54.3, fans: [] }, { name: "B550", part: "board", celsius: null, fans: [890] }])` }),
  });
  await page.locator('#dock > [data-id="sys"]').click();
  await page.getByRole("button", { name: "Turn on sensors", exact: true }).click();
  const cpu = page.locator(".reading-card", { hasText: "Ryzen 7" });
  await cpu.waitFor();
  assert.match(await cpu.textContent(), /54 °C/);
  assert.match(await page.locator(".reading-card", { hasText: "B550" }).textContent(), /890 RPM/);
  assert.deepEqual(errors, []); await page.close();
});

test("each plugin says what it brings; who makes it is one click further", async () => {
  const { page, errors } = await openPage(browser, port, "settings.html", {
    cfg: makeConfig({ pinned: [] }),
    initScript: backend({ partner_status: `(a) => ({ installed: a.id === "hex", path: a.id === "hex" ? "C:/hex.exe" : null })`, plugin_status: `() => ({ installed: false })` }),
  });
  await page.getByRole("navigation").getByRole("button", { name: "Plugins", exact: true }).click();
  const hex = page.locator('.plugin-card[data-setting-label="Hex"]');
  await hex.getByText("Dictate instead of typing").waitFor();
  assert.equal(await page.getByText("Anomaly").count(), 0);
  await hex.getByRole("button", { name: /Dictate instead/ }).click();
  await hex.getByText(/made by Anomaly/).waitFor();
  await hex.getByRole("button", { name: "Add to dock", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0]?.action === "dictate");
  assert.equal(await hex.getByRole("button", { name: "Add to dock", exact: true }).count(), 0);
  // Not on this PC: where to get it, never a download by Booki.
  await page.locator('.plugin-card[data-setting-label="Blip"]').getByRole("button", { name: "Get it" }).waitFor();
  assert.deepEqual(errors, []); await page.close();
});

test("updates put the dock's apps first and fold the components away", async () => {
  const update = (name, more = {}) => ({ name, id: `x.${name}`, current: "1", available: "2", component: false, ...more });
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [app("z", "Zoom", "C:/Menu/Zoom.lnk"), { id: "u", kind: "widget", widget: "updates", style: {} }] }),
    initScript: backend({ plugin_status: `() => ({ installed: true })`, app_updates: `() => (${JSON.stringify([update("Visual C++", { component: true }), update("Atom", { path: "C:/Menu/Atom.lnk" }), update("Zoom", { path: "C:/Menu/Zoom.lnk" })])})` }),
  });
  await page.locator('#dock > [data-id="u"]').click();
  await page.locator(".update-row").first().waitFor();
  assert.deepEqual(await page.locator(".update-row strong").allTextContents(), ["Zoom", "Atom", "Visual C++"]);
  assert.equal(await page.getByText("Visual C++").isVisible(), false);
  await page.getByText("Components (1)").click();
  assert.equal(await page.getByText("Visual C++").isVisible(), true);
  assert.deepEqual(errors, []); await page.close();
});

test("paired headphones connect with a click, and one that does not answer says so", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", {
    cfg: makeConfig({ autoHideMode: "off", pinned: [{ id: "b", kind: "widget", widget: "bluetooth", style: {} }] }),
    initScript: `window.__on = { A: false, B: false };` + backend({ audio_devices: `() => [["A", "AirPods"], ["B", "Speaker"]].map(([address, name]) => ({ address, name, connected: window.__on[address] }))`, audio_connect: `(a) => (a.address === "A" ? (window.__on.A = a.connect, true) : false)` }),
  });
  await page.locator('#dock > [data-id="b"]').click();
  await page.getByRole("button", { name: "Connect: AirPods", exact: true }).click();
  await page.getByRole("button", { name: "Disconnect: AirPods", exact: true }).waitFor();
  await page.getByRole("button", { name: "Connect: Speaker", exact: true }).click();
  await page.getByText("No answer. Is it on and nearby?").waitFor();
  assert.equal(await page.getByRole("button", { name: "Connect: Speaker", exact: true }).isEnabled(), true);
  assert.deepEqual(errors, []); await page.close();
});
