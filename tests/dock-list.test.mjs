/* Apps & folders: the dock as a list that is put in order by dragging. */
import test from "node:test";
import assert from "node:assert/strict";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { dropAt, listRows } from "../src/settings/dock-list-model.js";
import { placePins, sortPins } from "../src/pins.js";
import { groupTitle } from "../src/group-name.js";
import { shelve } from "../src/dock/app-candidates.js";

const app = (id, name = id) => ({ id, kind: "app", name, path: `C:/${id}.exe`, args: [] });
const group = (id, ...children) => ({ id, kind: "group", name: id, path: "", args: [], children });
const ids = (rows) => rows.map((item) => (item.children ? [item.id, ...item.children.map((child) => child.id)] : item.id));
/** Rows of 40 px, one under another. */
const boxes = (pinned, open = []) => listRows(pinned, new Set(open)).map((row, index) => ({ ...row, top: index * 40, bottom: index * 40 + 40 }));

test("a drop goes before or after a row, into a group, or out of it", () => {
  const dock = [app("a"), group("g", app("b"), app("c")), app("d")];
  const closed = boxes(dock), open = boxes(dock, ["g"]); // a, g, (b, c,) d
  const at = (rows, y, more = {}) => { const to = dropAt(rows, { x: 100, y, inset: 40, ids: ["z"], ...more }); delete to.line; return to; };
  assert.deepEqual(at(closed, 5), { groupId: null, beforeId: "a" });
  assert.deepEqual(at(closed, 35), { groupId: null, beforeId: "g" });
  assert.deepEqual(at(closed, 60), { groupId: "g", beforeId: null, into: "g" });
  assert.deepEqual(at(closed, 78), { groupId: null, beforeId: "d" });
  assert.deepEqual(at(closed, 500), { groupId: null, beforeId: null });
  assert.deepEqual(at(open, 76), { groupId: "g", beforeId: "b" }, "just under an open group is its first place");
  assert.deepEqual(at(open, 115), { groupId: "g", beforeId: "c" });
  assert.deepEqual(at(open, 158), { groupId: "g", beforeId: null }, "the end of the group");
  assert.deepEqual(at(open, 158, { x: 10 }), { groupId: null, beforeId: "d" }, "further left is out of it");
  // A group never goes into another: it goes around.
  assert.deepEqual(at(open, 90, { ids: ["h"], group: true }), { groupId: null, beforeId: "g" });
  assert.deepEqual(at(open, 150, { ids: ["h"], group: true }), { groupId: null, beforeId: "d" });
});

test("several pins move together and keep their order", () => {
  const dock = [app("a"), app("b"), group("g", app("c")), app("d")];
  assert.deepEqual(ids(placePins(dock, ["a", "d"], { groupId: "g" })), ["b", ["g", "c", "a", "d"]]);
  assert.deepEqual(ids(placePins(dock, ["b", "c"], { beforeId: "a" })), ["b", "c", "a", ["g"], "d"]);
  assert.deepEqual(ids(placePins(dock, ["a", "b"], { beforeId: "b" })), ["a", "b", ["g", "c"], "d"], "before itself is where it is");
});

test("sorting respects separators and leaves widgets where they are", () => {
  const clock = { id: "w", kind: "widget", widget: "clock" }, line = { id: "s", kind: "separator" };
  const dock = [app("c"), clock, app("a"), line, app("z"), app("b")];
  assert.deepEqual(ids(sortPins(dock, "name")), ["a", "w", "c", "s", "b", "z"]);
  assert.deepEqual(ids(sortPins(dock, "kind")), ["c", "a", "w", "s", "z", "b"]);
  const rank = { a: 0, z: 1 };
  assert.deepEqual(ids(sortPins(dock, "used", { rankOf: (item) => rank[item.id] ?? Infinity })), ["a", "w", "c", "s", "z", "b"]);
});

test("a group nobody named says what it holds", () => {
  const of = (name, ...names) => groupTitle({ name, children: names.map((n) => ({ name: n })) });
  assert.equal(of("Grupo", "Illustrator", "Canva", "Photoshop"), "Illustrator, Canva +1");
  assert.equal(of("", "Claude"), "Claude");
  assert.equal(of("Trabajo", "Claude"), "Trabajo");
});

test("the app list is split once: most used, open, the rest and Windows' tools", () => {
  const row = (name, more = {}) => ({ name, path: `C:/${name}.lnk`, key: name, tool: false, open: false, ...more });
  const shelf = { apps: [row("Atom", { used: 1 }), row("Cmd", { tool: true }), row("Edit", { used: 0 }), row("Mail", { open: true }), row("Notes")], keys: { "C:/other/notes.exe": "Notes" } };
  const names = (sections) => Object.values(sections).map((rows) => rows.map((item) => item.name + (item.pinned ? "*" : "")));
  const pinned = [{ id: "n", kind: "app", path: "C:/other/notes.exe" }];
  assert.deepEqual(names(shelve(shelf, pinned)), [["Edit", "Atom"], ["Mail"], ["Notes*"], ["Cmd"]], "another shortcut to a pinned app counts as pinned");
  assert.deepEqual(names(shelve(shelf, pinned, "", { ignored: ["c:/edit.lnk"] })), [["Atom"], ["Mail"], ["Edit", "Notes*"], ["Cmd"]]);
  assert.deepEqual(names(shelve(shelf, pinned, "cmd")), [[], [], [], ["Cmd"]]);
});

const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });
const openApps = async (pinned, { init = "", viewport = { width: 1100, height: 800 } } = {}) => {
  const opened = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned }), viewport, initScript: init });
  await opened.page.getByRole("navigation").getByRole("button", { name: "Apps & folders", exact: true }).click();
  return { ...opened, row: (name) => opened.page.locator(".dock-list > li").filter({ has: opened.page.getByRole("button", { name, exact: true }) }) };
};
const saved = (page) => page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned.map((item) => item.children?.length ? [item.id, ...item.children.map((child) => child.id)] : item.id));
const until = async (page, wanted) => { for (let i = 0; i < 40 && JSON.stringify(await saved(page)) !== JSON.stringify(wanted); i++) await page.waitForTimeout(50); assert.deepEqual(await saved(page), wanted); };
const dragTo = async (page, from, to, { x = 200, part = 0.5 } = {}) => {
  const a = await from.boundingBox(), b = await to.boundingBox();
  await page.mouse.move(a.x + 200, a.y + a.height / 2); await page.mouse.down();
  await page.mouse.move(a.x + 200, a.y + a.height / 2 + 10); await page.mouse.move(b.x + x, b.y + b.height * part, { steps: 5 });
  await page.mouse.up();
};

test("dragging puts the dock in order, files into a group and takes out of it, and can be undone", async () => {
  const { page, errors, row } = await openApps([app("a", "Alpha"), app("b", "Beta"), group("g", app("c", "Gamma"))]);
  await dragTo(page, row("Beta"), row("Alpha"), { part: 0.1 });
  await until(page, ["b", "a", ["g", "c"]]);
  await dragTo(page, row("Alpha"), row("g"));
  await until(page, ["b", ["g", "c", "a"]]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await until(page, ["b", "a", ["g", "c"]]);
  await page.getByRole("button", { name: "Unfold g" }).click();
  await dragTo(page, row("Gamma"), row("Beta"), { part: 0.1 });
  await until(page, ["c", "b", "a", "g"]);
  assert.equal(await page.locator(".ui-breadcrumb").count(), 0, "ending a drag is not a click");
  // Escape leaves everything as it was.
  const box = await row("Beta").boundingBox();
  await page.mouse.move(box.x + 200, box.y + 20); await page.mouse.down(); await page.mouse.move(box.x + 200, box.y + 90, { steps: 4 });
  await page.keyboard.press("Escape"); await page.mouse.up();
  await page.waitForTimeout(150);
  assert.deepEqual(await saved(page), ["c", "b", "a", "g"]);
  assert.deepEqual(errors, []); await page.close();
});

test("the keyboard moves, removes and opens a row, and keeps the focus on it", async () => {
  const { page, errors, row } = await openApps([app("a", "Alpha"), app("b", "Beta"), group("g", app("c", "Gamma"))]);
  await row("Beta").getByRole("button", { name: "Beta", exact: true }).focus();
  await page.keyboard.press("Alt+ArrowUp");
  await until(page, ["b", "a", ["g", "c"]]);
  await page.waitForFunction(() => document.activeElement.getAttribute("aria-label") === "Beta");
  await page.keyboard.press("ArrowDown"); await page.keyboard.press("Delete");
  await until(page, ["b", ["g", "c"]]);
  await page.keyboard.press("ArrowRight");
  await row("Gamma").waitFor();
  await page.keyboard.press("Enter");
  assert.equal(await page.locator('.ui-breadcrumb [aria-current="page"]').innerText(), "g");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => document.activeElement.getAttribute("aria-label") === "g");
  assert.deepEqual(errors, []); await page.close();
});

test("several are chosen like in Explorer and grouped at once, and the group asks for its name", async () => {
  const { page, errors, row } = await openApps([app("a", "Alpha"), app("b", "Beta"), app("c", "Gamma"), app("d", "Delta")]);
  await row("Beta").getByRole("button", { name: "Beta", exact: true }).click({ modifiers: ["Control"] });
  await row("Delta").getByRole("button", { name: "Delta", exact: true }).click({ modifiers: ["Shift"] });
  await page.getByText("3 selected").waitFor();
  await row("Gamma").getByRole("checkbox").uncheck();
  await page.getByRole("button", { name: "Group", exact: true }).click();
  await page.waitForFunction(() => document.activeElement.classList.contains("group-hero-name"));
  await page.keyboard.type("Work");
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.find((item) => item.kind === "group")?.name === "Work");
  assert.deepEqual((await saved(page)).map((item) => Array.isArray(item) ? item.slice(1) : item), ["a", ["b", "d"], "c"]);
  assert.deepEqual(errors, []); await page.close();
});

test("a search finds what is on the dock, inside groups too, and offers the apps that are not", async () => {
  const init = `{ const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (cmd, args) => cmd === "list_installed_apps" ? Promise.resolve([{ items: [{ name: "Beta", path: "C:/b.exe" }, { name: "Better", path: "C:/better.exe" }] }]) : old(cmd, args); }`;
  const { page, errors, row } = await openApps([app("a", "Alpha"), group("g", app("b", "Beta"))], { init });
  await page.getByRole("searchbox", { name: "Search your dock and your apps" }).fill("bet");
  await row("Beta").waitFor();
  assert.equal(await page.locator(".dock-list > li").count(), 1);
  await page.getByRole("button", { name: "Add app: Better", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.at(-1).path === "C:/better.exe");
  assert.equal(await page.getByRole("button", { name: /Add app: Beta/ }).count(), 0, "what is on the dock is not offered again");
  assert.deepEqual(errors, []); await page.close();
});

test("an app that is gone from the PC is marked, and widgets open their own settings", async () => {
  const init = `{ window.__opened = []; const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (cmd, args = {}) => cmd === "paths_exist" ? Promise.resolve(args.paths.map((path) => !path.includes("b.exe"))) : (cmd.startsWith("open_settings") && window.__opened.push(args), old(cmd, args)); }`;
  const { page, errors, row } = await openApps([app("a", "Alpha"), app("b", "Beta"), { id: "w", kind: "widget", widget: "clock", style: {} }], { init });
  await row("Beta").getByText("Not found").waitFor();
  assert.equal(await page.locator(".dock-row-missing").count(), 1);
  await row("Clock").getByRole("button", { name: "Clock", exact: true }).click();
  assert.deepEqual(await page.evaluate(() => window.__opened), [{ tab: "widget:w" }]);
  assert.deepEqual(errors, []); await page.close();
});
