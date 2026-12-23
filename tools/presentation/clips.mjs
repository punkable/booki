/* README clips: short animated WebP loops recorded from the real built UI
   with sample data, over a photo wallpaper with brand app icons (see
   desk-kit.mjs) so they look like a real desktop. Chromium's screencast films each scene; ffmpeg turns it
   into a small looping WebP in docs/presentation/. English only.

   Run `npm run build` at the repository root first. Needs ffmpeg on PATH. */
/* global document, window */
import { mkdirSync, rmSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { serveDist, launchBrowser, openPage, makeConfig } from '../../tests/harness.mjs';
import { bridgePatch, studioPatch } from './fixtures.mjs';
import { wallpaper, icons, app, folders, CURSOR, SONG } from './desk-kit.mjs';

globalThis.__readFile = (p) => readFileSync(p);
const here = dirname(fileURLToPath(import.meta.url));
const tmp = resolve(here, 'public/clips'); rmSync(tmp, { recursive: true, force: true }); mkdirSync(tmp, { recursive: true });
const out = resolve(here, '../../docs/presentation');
const fontPath = resolve(here, 'fonts/Inter.ttf');

const widget = (name, style) => ({ id: `w-${name}`, kind: 'widget', widget: name, ...(style ? { style } : {}) });
const sample = `(() => { const old = window.__TAURI__.core.invoke;
  window.__TAURI__.core.invoke = (cmd, args = {}) => {
    if (cmd === 'device_batteries') return Promise.resolve([{ name: 'MX Master 3S', kind: 'mouse', level: 78, source: 'logitech' }, { name: 'MX Keys Mini', kind: 'keyboard', level: 18, source: 'logitech' }, { name: 'WH-1000XM5', kind: 'headset', level: 64, charging: true, source: 'bluetooth' }]);
    if (cmd === 'media_info') return Promise.resolve(${JSON.stringify(SONG)});
    if (cmd === 'running_windows' || cmd === 'list_windows') return Promise.resolve([]);
    return old(cmd, args);
  }; })();`;
// The drawn pointer follows the real mouse; recorded video has none.
const pointer = `(() => { addEventListener('DOMContentLoaded', () => { const c = document.createElement('div'); c.id = 'fake-cursor'; c.innerHTML = atob("${Buffer.from(CURSOR).toString("base64")}");
  c.style.cssText = 'position:fixed;left:-40px;top:-40px;z-index:2147483647;pointer-events:none;filter:drop-shadow(0 2px 3px rgba(0,0,0,.35))'; document.documentElement.append(c);
  addEventListener('pointermove', (e) => { c.style.left = e.clientX + 'px'; c.style.top = e.clientY + 'px'; }, true); }); })();`;
const init = bridgePatch(icons) + studioPatch(fontPath, { clock: '2026-10-21T09:41:00Z' }) + sample + pointer;
const { srv, port } = await serveDist();
const browser = await launchBrowser();
const only = process.argv.slice(2); // clip names, or all of them
async function record(name, file, cfg, viewport, scene, wall, extra = '') {
  if (only.length && !only.includes(name)) return;
  const dir = resolve(tmp, name); mkdirSync(dir);
  const camera = { newPage: (options) => browser.newPage({ ...options, timezoneId: 'UTC', deviceScaleFactor: 2 }) };
  const { page, errors } = await openPage(camera, port, file, { cfg: makeConfig({ language: 'en', captureVisible: true, ...cfg }), viewport, initScript: init + extra });
  await page.evaluate(() => document.fonts.ready);
  if (wall) await page.addStyleTag({ content: `html { background: url(${await wallpaper(wall)}) center 70% / cover !important; } body { background: transparent !important; }` });
  await page.waitForTimeout(600);
  // Chromium hands over each frame it paints with its time; nothing else is
  // needed to film the page.
  const cdp = await page.context().newCDPSession(page);
  const frames = [];
  cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    frames.push({ at: metadata.timestamp, data });
    cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 94, everyNthFrame: 1 });
  await scene(page);
  await cdp.send('Page.stopScreencast');
  await page.close();
  if (errors.length) console.warn(name, errors);
  const list = frames.map((frame, n) => {
    writeFileSync(resolve(dir, `${n}.jpg`), Buffer.from(frame.data, 'base64'));
    const next = frames[n + 1]?.at ?? frame.at + 0.6;
    return `file '${n}.jpg'\nduration ${Math.max(0.001, next - frame.at).toFixed(4)}`;
  });
  writeFileSync(resolve(dir, 'frames.txt'), `${list.join('\n')}\nfile '${frames.length - 1}.jpg'\n`);
  const target = resolve(out, `clip-${name}.webp`);
  const width = name === 'notch' ? 760 : 900;
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', resolve(dir, 'frames.txt'),
    '-vf', `fps=24,scale=${width}:-2:flags=lanczos`, '-loop', '0', '-c:v', 'libwebp_anim', '-quality', '76', '-compression_level', '6', target]);
  console.log(`clip-${name}.webp`);
}
const pause = (page, ms) => page.waitForTimeout(ms);

// 1. Magnification following the pointer across the bar.
await record('magnify', 'index.html', { theme: 'light', surfaceStyle: 'glass', autoHideMode: 'off', zoom: 1.6, pinned: ['chrome', 'spotify', 'discord', 'figma', 'notion', 'obsidian', 'code', 'github', 'steam', 'claude'].map((k) => app(k)) }, { width: 1100, height: 300 }, async (page) => {
  const box = await page.locator('#dock').boundingBox();
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x - 40, y);
  await page.mouse.move(box.x + box.width + 20, y, { steps: 90 });
  await page.mouse.move(box.x + box.width * 0.3, y, { steps: 60 });
  await pause(page, 500);
  await page.mouse.move(box.x + box.width * 0.3, box.y - 120, { steps: 20 });
  await pause(page, 700);
}, 'valley');

// 2. A widget opens its details with one click.
await record('widgets', 'index.html', { theme: 'dark', surfaceStyle: 'glass', autoHideMode: 'off', pinned: [widget('clock'), widget('devices'), widget('system', { metrics: ['cpu', 'ram'] }), widget('volume')] }, { width: 900, height: 560 }, async (page) => {
  await pause(page, 600);
  const tile = page.locator('[data-id="w-devices"]');
  const b = await tile.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 20 });
  await pause(page, 300);
  await tile.click();
  await pause(page, 1600);
  await page.keyboard.press('Escape');
  await pause(page, 700);
}, 'peaks');

// 3. The widget gallery: add one, then tune it in the side sheet.
await record('gallery', 'settings.html', { theme: 'light', pinned: [widget('clock'), widget('devices')] }, { width: 1180, height: 760 }, async (page) => {
  await page.getByRole('navigation').getByText('Widgets', { exact: true }).click();
  await pause(page, 900);
  const open = page.locator('.widgets-commands .button-accent');
  const o = await open.boundingBox();
  await page.mouse.move(o.x + o.width / 2, o.y + o.height / 2, { steps: 20 });
  await open.click();
  await pause(page, 1000);
  const add = page.locator('.widget-add-dialog .catalog-card').filter({ hasText: 'Weather' }).getByRole('button', { name: /Add/ });
  const b = await add.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 25 });
  await pause(page, 300);
  await add.click();
  await pause(page, 1300);
  await page.getByRole('tab', { name: 'Appearance', exact: true }).click();
  await pause(page, 900);
  await page.locator('.widget-sheet .swatch').nth(9).click();
  await pause(page, 1400);
});

// 4. The notch: passing over it does nothing; stopping opens a line, then all.
await record('notch', 'notch.html', { theme: 'dark', notchMode: 'floating', notchVisibility: 'always', notchMusic: 'playing', notchLive: { hoverPreview: true }, autoHideMode: 'smart', pinned: [] }, { width: 620, height: 200 }, async (page) => {
  await page.addStyleTag({ content: '#notch-pill { translate: 0 -26px; }' });
  await page.evaluate(() => { for (const [provider, state] of [['claude', 'working'], ['codex', 'working']]) for (const cb of window.__listeners['booki://agent-activity'] || []) cb({ payload: { provider, state, since: Date.now() - 180000 } }); });
  const b = await page.locator('#notch-pill').boundingBox();
  const y = b.y + b.height / 2, x = b.x + b.width / 2;
  await page.mouse.move(60, y - 40);
  await pause(page, 500);
  await page.mouse.move(560, y + 4, { steps: 28 });
  await pause(page, 600);
  await page.mouse.move(x, y, { steps: 26 });
  await pause(page, 3000);
  await page.mouse.move(80, 40, { steps: 22 });
  await pause(page, 1000);
}, 'peaks');

// 5. A group opens from its tile, then Downloads by date, then a folder of photos.
await record('folders', 'index.html', { theme: 'light', surfaceStyle: 'glass', autoHideMode: 'off', magnification: false, iconSize: 52, pinned: [app('chrome'), app('spotify'), { id: 'grp-work', kind: 'group', name: 'Work', style: { color: '#6b69d6', glyph: 'zap' }, children: ['code', 'github', 'figma', 'notion', 'obsidian', 'claude', 'discord', 'telegram'].map((k) => app(k)) }, { id: 'downloads', kind: 'folder', name: 'Downloads', path: 'C:/Users/me/Downloads' }, { id: 'trip', kind: 'folder', name: 'Trip', path: 'C:/Users/me/Pictures/Trip' }, widget('clock')] }, { width: 1000, height: 700 }, async (page) => {
  const go = async (id) => { const b = await page.locator(`#dock > [data-id="${id}"]`).boundingBox(); await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 24 }); await pause(page, 200); await page.locator(`#dock > [data-id="${id}"]`).click(); await page.locator('#stack.open').waitFor(); };
  await pause(page, 400);
  await go('grp-work'); await pause(page, 1700);
  await go('downloads'); await pause(page, 2000);
  await go('trip'); await pause(page, 900);
  const cell = await page.locator('.stack-item').nth(4).boundingBox();
  await page.mouse.move(cell.x + cell.width / 2, cell.y + cell.height / 2, { steps: 24 }); await pause(page, 1300);
  await page.keyboard.press('Escape'); await pause(page, 500);
}, 'valley', await folders(Date.parse('2026-10-21T09:41:00Z') / 1000));

await browser.close(); srv.close();
rmSync(tmp, { recursive: true, force: true });
