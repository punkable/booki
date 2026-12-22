/* Tasks with a time: the model, the panel and the notice's buttons. */
import test from "node:test";
import assert from "node:assert/strict";
import { dayKey, makeReminder, markDone, parseTime, reminderLabel, splitTime, taskDone, upcoming } from "../src/dock/remind-model.js";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const now = new Date(2026, 11, 22, 15, 0); // a Tuesday

test("times are read the way people write them", () => {
  assert.deepEqual(["9:30", "9.5", "21h15", "24:00", "9:75", "noon"].map(parseTime), ["09:30", "09:05", "21:15", null, null, null]);
  assert.deepEqual(splitTime("Call Ana 17:30", now), { text: "Call Ana", remind: { at: "17:30", days: [], date: "2026-12-22" } });
  assert.deepEqual(splitTime("17:30", now), { text: "17:30" }, "a time alone is a text");
  assert.deepEqual(splitTime("Buy 2 breads", now), { text: "Buy 2 breads" });
});

test("a time already gone means tomorrow, and says so", () => {
  assert.equal(makeReminder("09:30", [], now).date, "2026-12-23");
  assert.equal(reminderLabel(makeReminder("09:30", [], now), now), "Tomorrow 09:30");
  assert.equal(reminderLabel(makeReminder("16:00", [], now), now), "Today 16:00");
  assert.equal(reminderLabel(makeReminder("16:00", [3, 1], now), now), "Mon Wed · 16:00");
  assert.equal(reminderLabel(makeReminder("16:00", [0, 1, 2, 3, 4, 5, 6], now), now), "Every day · 16:00");
});

test("a repeating task ticked off today is open again tomorrow", () => {
  const task = markDone({ id: "a", text: "x", remind: { at: "09:00", days: [1, 2], date: dayKey(now), snooze: 5 } }, true, now);
  assert.equal(taskDone(task, now), true);
  assert.equal(task.remind.snooze, 0);
  assert.equal(taskDone(task, new Date(2026, 11, 23, 8)), false);
  assert.equal(taskDone({ done: true }, now), true);
});

test("what is coming is listed soonest first, without what is done or past", () => {
  const pins = [{ kind: "group", children: [{ style: { tasks: [
    { text: "late", remind: { at: "09:00", days: [], date: "2026-12-20" } },
    { text: "weekly", done: true, doneOn: dayKey(now), remind: { at: "10:00", days: [2], date: "2026-12-22" } },
    { text: "done", done: true, remind: { at: "18:00", days: [], date: "2026-12-22" } },
    { text: "plain" },
  ] } }] }, { style: { tasks: [{ text: "today", remind: { at: "18:30", days: [], date: "2026-12-22" } }] } }];
  assert.deepEqual(upcoming(pins, now).map(({ text, when }) => [text, dayKey(when)]), [["today", "2026-12-22"], ["weekly", "2026-12-29"]]);
});

const focus = (tasks = []) => makeConfig({ pinned: [{ id: "f", kind: "widget", widget: "focus", name: "Focus", style: { tasks } }] });
const tasks = (page) => page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks);
const panel = async (tasks) => {
  const opened = await openPage(browser, port, "index.html", { cfg: focus(tasks), viewport: { width: 1200, height: 760 } });
  await opened.page.locator('.tile[data-id="f"]').click();
  await opened.page.locator(".productivity-panel.is-open").waitFor();
  return opened;
};

test("a task gets its time while typing, then its days in the panel", async () => {
  const { page, errors } = await panel([]);
  await page.getByRole("textbox", { name: "Add task", exact: true }).fill("Water the plants 23:59");
  await page.keyboard.press("Enter");
  await page.locator(".task-when").waitFor();
  assert.match(await page.locator(".task-when").innerText(), /23:59$/);
  await page.locator(".task-when").click();
  const time = page.getByRole("textbox", { name: "Time", exact: true });
  await time.fill("25:00");
  assert.equal(await page.locator(".task-remind small").textContent(), "Write a time, like 9:30");
  await time.fill("7:15");
  await page.getByRole("button", { name: "Monday", exact: true }).click();
  await page.getByRole("button", { name: "Friday", exact: true }).click();
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks[0].remind.at === "07:15");
  assert.deepEqual((await tasks(page))[0].remind.days, [1, 5]);
  assert.equal(await page.locator(".task-when").innerText(), "Mon Fri · 07:15");
  await page.locator(".task-when").click();
  await page.locator(".task-remind").getByRole("button", { name: "Remove", exact: true }).click();
  await waitForAsyncCondition(page, async () => !(await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks[0].remind);
  assert.deepEqual(errors, []); await page.close();
});

test("when it rings, its buttons finish it or put it off", async () => {
  const task = { id: "t", text: "Call Ana", done: false, remind: { at: "09:30", days: [], date: "2026-12-22" } };
  const { page, errors } = await openPage(browser, port, "index.html", { cfg: focus([task]), initScript: `{ const real = window.__TAURI__.core.invoke; window.__notices = []; window.__TAURI__.core.invoke = (cmd, args) => { if (cmd === "dnd_state") return Promise.resolve(false); if (cmd === "notch_notice") { window.__notices.push(args); return Promise.resolve(true); } return real(cmd, args); }; }` });
  const ring = () => page.evaluate(() => { window.__notices.length = 0; for (const cb of window.__listeners["booki://reminder"]) cb({ payload: { widget: "f", task: "t", text: "Call Ana", at: "09:30" } }); });
  const press = async (index) => {
    await waitForAsyncCondition(page, () => window.__notices.length === 1);
    await page.evaluate((index) => { for (const cb of window.__listeners["booki://notice-action"]) cb({ payload: { id: window.__notices[0].actionId, index } }); }, index);
  };
  await ring();
  await press(1);
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks[0].remind.snooze > Date.now());
  assert.deepEqual(await page.evaluate(() => [window.__notices[0].title, window.__notices[0].detail, ...window.__notices[0].actionLabels]), ["Call Ana", "09:30", "Done", "In 10 min"]);
  await ring();
  await press(0);
  await waitForAsyncCondition(page, async () => { const t = (await window.__TAURI__.core.invoke("get_config")).pinned[0].style.tasks[0]; return t.done && !t.remind.snooze; });
  assert.deepEqual(errors, []); await page.close();
});

test("the clock's panel lists what is coming and marks its days", async () => {
  const cfg = makeConfig({ pinned: [{ id: "c", kind: "widget", widget: "clock", name: "Clock", style: {} }, { id: "f", kind: "widget", widget: "focus", name: "Focus", style: { tasks: [{ id: "t", text: "Stand up", remind: { at: "23:59", days: [0, 1, 2, 3, 4, 5, 6], date: "2026-01-01" } }] } }] });
  const { page, errors } = await openPage(browser, port, "index.html", { cfg, viewport: { width: 1200, height: 760 } });
  await page.locator('.tile[data-id="c"]').click();
  assert.match(await page.locator(".agenda li").first().innerText(), /23:59\s+Stand up/);
  assert.equal(await page.locator(".focus-calendar .today.has-reminder").count(), 1);
  assert.deepEqual(errors, []); await page.close();
});
