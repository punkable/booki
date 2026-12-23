import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });
const shortcut = { id: "link", name: "Editor", kind: "app", path: "C:/Users/Test/Desktop/Editor.lnk", args: [] };
const event = (page, name, payload) => page.evaluate(([name, payload]) => {
  for (const cb of window.__listeners[name] || []) cb({ payload });
}, [name, payload]);

test("Win+D desktop signal reveals a smart dock even with click trigger", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ autoHideMode: "smart", pinned: [shortcut] }) });
  await event(page, "booki://scene", { occluded: true });
  await page.waitForTimeout(300);
  assert.equal(await page.evaluate(() => document.body.classList.contains("tucked")), true);
  await event(page, "booki://scene", { desktop: true });
  await page.waitForFunction(() => !document.body.classList.contains("tucked"), undefined, { timeout: 5000 });
  assert.equal(await page.evaluate(() => document.body.classList.contains("tucked")), false);
  await event(page, "booki://scene", { desktop: false });
  await event(page, "booki://scene", { occluded: true });
  await page.waitForTimeout(300);
  assert.equal(await page.evaluate(() => document.body.classList.contains("tucked")), true);
  assert.deepEqual(errors, []);
  await page.close();
});

test("shortcut launches as a shortcut and transfer failure leaves the pin intact", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [shortcut] }) });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    window.__calls = [];
    window.__TAURI__.core.invoke = (cmd, args) => {
      window.__calls.push({ cmd, args });
      if (cmd === "relocate_shortcut") return Promise.reject("disk full");
      return old(cmd, args);
    };
  });
  const tile = page.locator('#dock > .tile[data-id="link"]');
  await tile.click();
  assert.equal(await page.evaluate(() => window.__calls.find(c => c.cmd === "launch_app").args.path), shortcut.path);
  await tile.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Organize", exact: true }).click();
  await page.getByRole("menuitem", { name: "Move shortcut into Booki", exact: true }).click();
  await page.waitForTimeout(150);
  assert.equal(await tile.count(), 1);
  assert.equal(await page.locator("#undo-toast .notice-copy").textContent(), "Could not move the shortcut. The original is preserved.");
  assert.deepEqual(errors, []);
  await page.close();
});

test("a folder loads later entries as it scrolls, keeping the ones already shown", async () => {
  const folder = { id: "folder", kind: "folder", name: "Files", path: "C:/Files" };
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [folder] }) });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    const rows = Array.from({ length: 60 }, (_, i) => ({ name: `File ${String(i).padStart(2, "0")}.txt`, path: `C:/Files/${i}.txt`, is_dir: false }));
    window.__TAURI__.core.invoke = (cmd, args) => cmd === "list_dir" ? Promise.resolve(rows.slice(args.offset, args.offset + args.limit)) : old(cmd, args);
  });
  await page.locator('.tile[data-id="folder"]').click();
  await page.locator(".stack-item").filter({ hasText: "File 23.txt" }).waitFor();
  assert.equal(await page.locator(".stack-item").count(), 36);
  const scrollEnd = () => page.locator("#stack .stack-grid").evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await scrollEnd();
  await page.locator(".stack-item").filter({ hasText: "File 59.txt" }).waitFor();
  assert.equal(await page.locator(".stack-item").count(), 60);
  assert.equal(await page.locator(".stack-name").first().textContent(), "File 00.txt");
  assert.equal(await page.locator(".stack-sentinel").count(), 0, "nothing left to load");
  assert.deepEqual(errors, []);
  await page.close();
});

test("a folder keeps loading while its end stays in view", async () => {
  const folder = { id: "folder", kind: "folder", name: "Files", path: "C:/Files" };
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [folder] }) });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    const rows = Array.from({ length: 160 }, (_, i) => ({ name: `File ${String(i).padStart(2, "0")}.txt`, path: `C:/Files/${i}.txt`, is_dir: false }));
    window.__TAURI__.core.invoke = (cmd, args) => cmd === "list_dir" ? Promise.resolve(rows.slice(args.offset, args.offset + args.limit)) : old(cmd, args);
    // Someone holding the scrollbar at the bottom: before each frame is drawn
    // the list is at its end again.
    const hold = () => { const el = document.querySelector("#stack .stack-grid"); if (el) el.scrollTop = el.scrollHeight; requestAnimationFrame(hold); };
    new MutationObserver(() => { const el = document.querySelector("#stack .stack-grid"); if (el) el.scrollTop = el.scrollHeight; }).observe(document.getElementById("stack"), { childList: true, subtree: true });
    hold();
  });
  await page.locator('.tile[data-id="folder"]').click();
  await page.locator(".stack-item").filter({ hasText: "File 159.txt" }).waitFor({ timeout: 8000 });
  assert.deepEqual(errors, []);
  await page.close();
});

test("changing language refreshes widget names and context menus", async () => {
  const cfg = makeConfig({ language: "es", pinned: [{ id: "clock", kind: "widget", widget: "clock" }] });
  const { page, errors } = await openPage(browser, port, "index.html", { cfg });
  await page.evaluate((cfg) => {
    const old = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (cmd, args) => cmd === "get_config" ? Promise.resolve({ ...cfg, language: "en" }) : old(cmd, args);
  }, cfg);
  await event(page, "booki://config-changed", null);
  await page.waitForTimeout(300);
  await page.locator('.tile[data-id="clock"]').click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove from dock", exact: true }).waitFor();
  assert.equal(await page.locator(".menu-head strong").textContent(), "Clock");
  assert.equal(await page.getByRole("menuitem", { name: "Remove from dock", exact: true }).count(), 1);
  assert.equal(await page.locator("html").getAttribute("lang"), "en");
  assert.deepEqual(errors, []);
  await page.close();
});

test("cancelling a group drag leaves the child inside its group", async () => {
  const child = { id: "child", name: "Child", kind: "app", path: "C:/child.exe" };
  // Keep the unrelated first-boot changelog acknowledgement out of the save count.
  const seenVersion = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version;
  const cfg = makeConfig({ seenVersion, pinned: [{ id: "group", name: "Group", kind: "group", children: [child, { ...child, id: "other", name: "Other" }] }] });
  const { page, errors } = await openPage(browser, port, "index.html", { cfg });
  await page.evaluate(() => {
    const old = window.__TAURI__.core.invoke;
    window.__saves = 0;
    window.__TAURI__.core.invoke = (cmd, args) => {
      if (cmd === "save_config") window.__saves++;
      return old(cmd, args);
    };
  });
  await page.locator('.tile[data-id="group"]').click();
  await page.locator('.stack-item[data-child-id="child"]').waitFor({ state: "visible" });
  await page.waitForTimeout(300);
  await page.evaluate(() => {
    const cell = document.querySelector('.stack-item[data-child-id="child"]');
    const rect = cell.getBoundingClientRect();
    cell.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, pointerId: 1, clientX: rect.x + 10, clientY: rect.y + 10 }));
    cell.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, pointerId: 1, clientX: 0, clientY: 0 }));
    cell.dispatchEvent(new PointerEvent("pointercancel", { bubbles: true, pointerId: 1 }));
  });
  await page.waitForTimeout(200);
  assert.equal(await page.evaluate(() => window.__saves), 0);
  assert.equal(await page.locator('.stack-item[data-child-id="child"]').count(), 1);
  assert.equal(await page.locator('.tile[data-id="child"]').count(), 0);
  assert.deepEqual(errors, []);
  await page.close();
});

test("a shortcut dragged out goes without a question; undo or the desktop are one click away", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [shortcut] }) });
  const rect = await page.locator('#dock > .tile[data-id="link"]').boundingBox();
  await page.mouse.move(rect.x + rect.width / 2, rect.y + rect.height / 2);
  await page.mouse.down();
  await page.mouse.move(rect.x + rect.width / 2, Math.max(0, rect.y - 110), { steps: 10 });
  await page.mouse.up();
  const pin = page.locator('#dock > .tile[data-id="link"]');
  await page.getByRole("button", { name: "Back to desktop", exact: true }).waitFor();
  assert.equal(await pin.count(), 0);
  // Ctrl+Z does the same as the button.
  await page.keyboard.press("Control+z");
  await pin.waitFor();
  assert.equal(await page.locator("#undo-toast:not(.hidden)").count(), 0);
  assert.deepEqual(errors, []);
  await page.close();
});

test("returning to the desktop from fullscreen restores a previously tucked dock", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ autoHideMode: "smart", pinned: [shortcut] }) });
  await event(page, "booki://scene", { occluded: true });
  await page.waitForTimeout(250);
  await event(page, "booki://scene", { fullscreen: true });
  await event(page, "booki://scene", { desktop: true });
  await event(page, "booki://scene", { fullscreen: false });
  await page.waitForTimeout(400);
  assert.equal(await page.evaluate(() => document.body.classList.contains("tucked")), false);
  assert.deepEqual(errors, []);
  await page.close();
});
