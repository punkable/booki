import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });
const group = { id: "work", kind: "group", name: "Work", children: [] };

test("group context menus stay compact and customization cancels drafts and restores focus", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [group] }), viewport: { width: 430, height: 520 } });
  const tile = page.locator('#dock > [data-id="work"]'); await tile.focus();
  await tile.click({ button: "right" });
  assert.equal(await page.locator('#ctx-menu .menu-swatches, #ctx-menu .menu-glyphs, #ctx-menu input').count(), 0);
  assert.equal(await page.locator('#ctx-menu [role="menuitem"]').count(), 5);
  await page.getByRole("menuitem", { name: "Customize", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Customize group", exact: true });
  await editor.getByRole("textbox", { name: "Name", exact: true }).fill("Draft name");
  await editor.getByRole("button", { name: "Colour", exact: true }).click();
  await editor.getByRole("button", { name: "Mocha Mousse · 17-1230", exact: true }).click();
  await editor.getByRole("button", { name: "Icon", exact: true }).click();
  await page.keyboard.press("Escape");
  assert.equal(await editor.locator('.customizer-picker:visible').count(), 0);
  assert.ok(await editor.isVisible());
  const bounds = await editor.boundingBox(); assert.ok(bounds.x >= 0 && bounds.y >= 0 && bounds.x + bounds.width <= 430 && bounds.y + bounds.height <= 520, JSON.stringify(bounds));
  await page.keyboard.press("Escape");
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.id), "work");
  const saved = await page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0]);
  assert.equal(saved.name, "Work"); assert.equal(saved.style?.color, undefined);
  assert.deepEqual(errors, []); await page.close();
});

test("background profiles are lazy, bounded and return with the keyboard without filling the root", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [group] }), viewport: { width: 600, height: 560 },
    initScript: `window.__profileReads=0;const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(cmd,args)=>{if(cmd==='profile_list'){window.__profileReads++;return Promise.resolve(Array.from({length:30},(_,i)=>'Workspace '+i));}return old(cmd,args);};` });
  await page.locator("#dock").dispatchEvent("contextmenu", { clientX: 300, clientY: 500 });
  assert.equal(await page.locator('#ctx-menu [role="menuitem"]').count(), 8);
  assert.equal(await page.locator('#ctx-menu .menu-styles').count(), 0);
  assert.equal(await page.evaluate(() => window.__profileReads), 0);
  await page.getByRole("menuitem", { name: "Dock profiles", exact: true }).click();
  await page.getByRole("menuitem", { name: "Workspace 29", exact: true }).waitFor();
  const box = await page.locator("#ctx-menu").boundingBox(); assert.ok(box.height <= 442 && box.y >= 0 && box.y + box.height <= 560, JSON.stringify(box));
  assert.ok(await page.locator("#ctx-menu").evaluate((el) => el.scrollHeight > el.clientHeight));
  await page.keyboard.press("ArrowLeft");
  assert.equal(await page.getByRole("menuitem", { name: "Workspace 29", exact: true }).count(), 0);
  await page.getByRole("menuitem", { name: "Organize", exact: true }).click();
  await page.getByRole("menuitem", { name: "App library", exact: true }).waitFor();
  await page.getByRole("menuitem", { name: "Back", exact: true }).click();
  assert.equal(await page.locator('#ctx-menu [role="menuitem"]').count(), 8);
  assert.deepEqual(errors, []); await page.close();
});

test("a failed group save keeps the staged name and selections available for retry", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [group] }),
    initScript: `window.__failSave=true;const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(cmd,args)=>cmd==='save_config'&&args?.patch?.pinned?.some((pin)=>pin.name==='Studio')&&window.__failSave?Promise.reject('test save failure'):old(cmd,args);` });
  await page.locator('#dock > [data-id="work"]').click({ button: "right" });
  await page.getByRole("menuitem", { name: "Customize", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Customize group", exact: true });
  await editor.getByRole("textbox", { name: "Name", exact: true }).fill("Studio");
  await editor.getByRole("button", { name: "Apply", exact: true }).click();
  await editor.getByRole("alert").waitFor();
  assert.equal(await editor.getByRole("textbox", { name: "Name", exact: true }).inputValue(), "Studio");
  assert.equal(await page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].name), "Work");
  await page.evaluate(() => { window.__failSave = false; });
  await editor.getByRole("button", { name: "Apply", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].name === "Studio");
  await editor.waitFor({ state: "hidden" });
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.id), "work");
  assert.deepEqual(errors, []); await page.close();
});

const members = ["Mail", "Editor", "Music"].map((name, i) => ({ id: `m${i}`, kind: "app", name, path: `C:/${name}.exe`, args: [] }));
const full = { ...group, children: members };
// Windows draws the blur here, as on a real PC: the page's own is only for what
// opens on top of another surface.
const native = `{const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(cmd,args)=>cmd==='set_material'?Promise.resolve(true):old(cmd,args);}`;
const names = (page) => page.evaluate(async () => { const [first, ...rest] = (await window.__TAURI__.core.invoke("get_config")).pinned; return [(first.children || []).map((child) => child.name).join(), ...rest.map((pin) => pin.name)]; });

test("an app inside a group has the menu it has outside, and leaves the dock from there with an undo", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [full], autoHideMode: "off" }), viewport: { width: 900, height: 620 } });
  await page.locator('#dock > [data-id="work"]').click();
  const cell = page.locator('#stack [data-child-id="m1"]');
  await page.locator("#stack.open").waitFor();
  await cell.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Remove from dock", exact: true }).waitFor();
  for (const name of ["Open", "Run as administrator", "Recent", "Customize", "Take out of group"]) assert.equal(await page.getByRole("menuitem", { name }).count(), 1, name);
  await page.getByRole("menuitem", { name: "Remove from dock", exact: true }).click();
  await cell.waitFor({ state: "detached" });
  assert.deepEqual(await names(page), ["Mail,Music"]);
  assert.equal(await page.locator("#stack.open").count(), 1, "the group stays open");
  await page.locator(".undo-toast button").click();
  await cell.waitFor();
  assert.deepEqual(await names(page), ["Mail,Editor,Music"], "back in its place");
  assert.deepEqual(errors, []); await page.close();
});

test("a menu over a group is not read through: the page blurs what is under it", async () => {
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: makeConfig({ pinned: [full], autoHideMode: "off", surfaceStyle: "glass" }), viewport: { width: 900, height: 620 }, initScript: native });
  await page.locator('#dock > [data-id="work"]').click();
  await page.locator("#stack.open.mat-ready").waitFor();
  const at = await page.locator('#stack [data-child-id="m1"]').boundingBox();
  await page.mouse.click(at.x + 30, at.y + 30, { button: "right" });
  await page.locator("#ctx-menu.mat-ready").waitFor();
  const [blur, alpha, left] = await page.locator("#ctx-menu").evaluate((menu) => { const style = getComputedStyle(menu); return [style.backdropFilter, Number(/\/ ([\d.]+)\)/.exec(style.backgroundColor)?.[1] ?? 1), menu.offsetLeft]; });
  assert.match(blur, /blur\(30px\)/);
  assert.ok(alpha >= 0.9, `fill ${alpha}`);
  assert.ok(Math.abs(left - (at.x + 30)) < 3, "opens at the pointer");
  assert.deepEqual(errors, []); await page.close();
});
