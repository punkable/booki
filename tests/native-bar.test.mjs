import test from 'node:test';
import assert from 'node:assert/strict';
import { serveDist, launchBrowser, openPage, makeConfig } from './harness.mjs';

/* The dock drawn by Rust: this page has no bar of its own to show, and opens
   only what Rust asks for. */
const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

const native = (first = true) => `(() => { const old = window.__TAURI__.core.invoke; window.__asked = [];
  window.__TAURI__.core.invoke = (cmd, args = {}) => {
    if (cmd === 'bar_engine') return Promise.resolve({ native: true, out: true, first: ${first} });
    if (['bar_page', 'bar_ask', 'page_ready', 'hide_dock', 'reveal_dock', 'set_hit_rects'].includes(cmd)) { window.__asked.push([cmd, args]); return Promise.resolve(null); }
    return old(cmd, args);
  }; })();`;
const pinned = [
  { id: 'a', kind: 'app', name: 'Notes', path: 'C:/notes.exe' },
  { id: 'g', kind: 'group', name: 'Tools', children: [{ id: 'b', kind: 'app', name: 'Paint', path: 'C:/paint.exe' }, { id: 'c', kind: 'app', name: 'Calc', path: 'C:/calc.exe' }] },
  { id: 't', kind: 'widget', widget: 'clock' }];
async function open(first) {
  const { page, errors } = await openPage(browser, port, 'index.html', { cfg: makeConfig({ pinned, autoHideMode: 'edge', magnification: false }), viewport: { width: 1200, height: 700 }, initScript: native(first) });
  await page.waitForFunction(() => window.__asked.some(([cmd]) => cmd === 'page_ready'));
  const tell = (event, payload) => page.evaluate(([name, value]) => { for (const cb of window.__listeners[name] || []) cb({ payload: value }); }, [event, payload]);
  const said = () => page.evaluate(() => window.__asked.filter(([cmd]) => cmd === 'bar_page').at(-1)?.[1].state);
  return { page, errors, said, act: (what) => tell('booki://bar-act', what), tell };
}

test('the page opens what the bar asks for and says when it is done', async () => {
  const { page, errors, act, said } = await open();
  assert.equal((await said()).open, false);
  assert.equal(await page.locator('#dock').evaluate((el) => getComputedStyle(el).backgroundColor), 'rgba(0, 0, 0, 0)');
  await act({ do: 'open', id: 'g', scroll: 0 });
  await page.locator('#stack.open').waitFor();
  await page.waitForFunction(() => window.__asked.filter(([cmd]) => cmd === 'bar_page').at(-1)[1].state.open === true);
  // Its own tile keeps it for the click that follows; another one closes it.
  await act({ do: 'close', id: 'g' });
  assert.equal(await page.locator('#stack.open').count(), 1);
  await act({ do: 'close', id: 'a' });
  await page.waitForFunction(() => window.__asked.filter(([cmd]) => cmd === 'bar_page').at(-1)[1].state.open === false);
  await act({ do: 'menu', id: 'a', x: 500, y: 600 });
  await page.locator('#ctx-menu:not(.hidden)').getByText('Notes', { exact: true }).waitFor();
  assert.deepEqual(errors, []);
  await page.close();
});

test('coming and going is left to Rust, and its bar takes no clicks', async () => {
  const { page, tell } = await open();
  await tell('booki://scene', { desktop: false, occluded: true, fullscreen: false, away: false });
  await page.waitForTimeout(900);
  const asked = await page.evaluate(() => window.__asked);
  assert.equal(asked.some(([cmd]) => cmd === 'hide_dock'), false);
  const rects = asked.filter(([cmd]) => cmd === 'set_hit_rects').at(-1);
  assert.deepEqual(rects ? [rects[1].rects, rects[1].all] : [[], false], [[], false]);
  await tell('booki://bar-out', false);
  assert.equal(await page.evaluate(() => document.body.classList.contains('tucked')), true);
  await page.close();
});

test('two tiles made into a group, and one taken off, are saved', async () => {
  const { page, act } = await open(false);
  const pins = () => page.evaluate(() => window.__TAURI__.core.invoke('get_config').then((cfg) => cfg.pinned.map((pin) => [pin.id, (pin.children || []).length])));
  await act({ do: 'merge', id: 'a', into: 'g' });
  await page.waitForFunction(() => document.querySelectorAll('#dock .tile[data-id="a"]').length === 0);
  assert.deepEqual(await pins(), [['g', 3], ['t', 0]]);
  await act({ do: 'remove', id: 't' });
  await page.waitForFunction(() => document.querySelectorAll('#dock .tile[data-id="t"]').length === 0);
  assert.deepEqual(await pins(), [['g', 3]]);
  await page.close();
});
