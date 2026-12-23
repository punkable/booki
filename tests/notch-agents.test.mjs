/* AI agents and the notch: never on the tab, never a reason to show it; the
   card lists who is at work when the pointer opens it. */
import test from "node:test";
import assert from "node:assert/strict";
import { assertBuilt, serveDist, launchBrowser, openPage, makeConfig } from "./harness.mjs";

assertBuilt();
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => {
  await browser.close();
  srv.close();
});

const event = (page, name, payload) => page.evaluate(([name, payload]) => {
  for (const cb of window.__listeners[name] || []) cb({ payload });
}, [name, payload]);
const agent = (page, provider, state, since = Date.now()) => event(page, "booki://agent-activity", { provider, state, since });
const chips = (page) => page.evaluate(() => [...document.querySelectorAll(".nc-chip")].map((c) => [c.dataset.agent, c.dataset.state, c.textContent.trim()]));

test("an agent changes nothing on the notch until someone opens it", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", { cfg: makeConfig({ notchVisibility: "always", edge: "bottom", language: "en" }), viewport: { width: 320, height: 110 },
    initScript: `window.__calls=[];const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(c,a)=>{window.__calls.push(c+(c==="notch_room"?a.height:""));return old(c,a);};` });
  await page.mouse.move(5, 5);
  const still = () => page.evaluate(() => [document.body.className, document.getElementById("notch-pill").getAttribute("aria-label"), document.getElementById("nl-text").textContent]);
  const before = await still();
  for (const state of ["working", "waiting", "error", "working"]) {
    await agent(page, "claude", state, Date.now() - 180000);
    assert.deepEqual(await still(), before, state);
  }
  assert.ok(!(await page.evaluate(() => window.__calls)).some((c) => /toast|notice/.test(c)), "and no message either");
  await page.locator("#notch-pill").hover();
  await page.locator(".nc-chip").waitFor();
  assert.deepEqual(await chips(page), [["claude", "working", "Claude working · 3 min"]]);
  // Several share the line, those waiting on you first.
  await agent(page, "hermes", "waiting"); await agent(page, "codex", "working");
  assert.deepEqual(await chips(page), [["hermes", "waiting", "Hermes"], ["claude", "working", "Claude"], ["codex", "working", "Codex"]]);
  assert.ok((await page.locator('.nc-chip[data-agent="hermes"] svg path').first().getAttribute("d")).length > 1000, "Hermes has its own mark");
  const fits = await page.evaluate(() => { const pill = document.getElementById("notch-pill").getBoundingClientRect(); return [...document.querySelectorAll(".nc-chip")].every((c) => { const r = c.getBoundingClientRect(); return r.left >= pill.left && r.right <= pill.right && r.top >= pill.top && r.bottom <= pill.bottom; }); });
  await page.waitForTimeout(400);
  assert.ok(fits);
  // The last one leaves and the card goes with it.
  for (const provider of ["claude", "hermes", "codex"]) await agent(page, provider, "done");
  await page.waitForFunction(() => !document.body.classList.contains("card"));
  assert.ok((await page.evaluate(() => window.__calls)).includes("notch_room34"));
  assert.deepEqual(errors, []); await page.close();
});

test("the setting turns agents off", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", { cfg: makeConfig({ notchVisibility: "always", edge: "bottom", notchAgents: false }) });
  await agent(page, "codex", "working");
  await page.locator("#notch-pill").hover(); await page.waitForTimeout(600);
  assert.equal(await page.evaluate(() => document.body.classList.contains("card")), false);
  assert.deepEqual(errors, []); await page.close();
});

test("music keeps its place and its button with an agent at work", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", {
    cfg: makeConfig({ notchVisibility: "always", notchMode: "smart" }), viewport: { width: 320, height: 110 },
    initScript: `window.__toggles=0; const old=window.__TAURI__.core.invoke;window.__TAURI__.core.invoke=(cmd,args)=>{
      if(cmd==='media_info')return Promise.resolve({title:'Background music',artist:'Player',playing:true});
      if(cmd==='media_toggle'){window.__toggles++;return Promise.resolve(true);}
      return old(cmd,args);
    };`,
  });
  await agent(page, "codex", "working");
  await page.keyboard.press("Tab");
  await page.getByRole("button", { name: "Play / pause", exact: true }).click();
  assert.equal(await page.evaluate(() => window.__toggles), 1);
  assert.match(await page.locator("#nc-title").textContent(), /Background music/);
  assert.equal((await chips(page))[0][0], "codex");
  assert.deepEqual(errors, []); await page.close();
});

test("download notice actions are visible and send only their opaque callback identity", async () => {
  const { page, errors } = await openPage(browser, port, "notch.html", {
    cfg: makeConfig({ notchVisibility: "always" }), viewport: { width: 440, height: 100 },
    initScript: `window.__actions=[];window.__TAURI__.event.emit=(name,payload)=>{if(name==='booki://notice-action')window.__actions.push(payload);return Promise.resolve();};`,
  });
  await event(page, "booki://notch-toast", { title: "Download complete", detail: "report.pdf", actionId: "opaque-id", actions: ["Show in folder", "Open file", "Copy path"] });
  await page.getByRole("button", { name: "Open file", exact: true }).click();
  assert.deepEqual(await page.evaluate(() => window.__actions), [{ id: "opaque-id", index: 1 }]);
  const bounds = await page.locator("#notch-toast-actions").boundingBox();
  assert.ok(bounds.y >= 0 && bounds.y + bounds.height <= 100, JSON.stringify(bounds));
  assert.deepEqual(errors, []); await page.close();
});
