/* README identity pieces: the banner with Booki's own wordmark, in light and
   dark, and the feature board. Every panel on the board is the real built
   interface with sample data, laid on Booki's colours; nothing is redrawn.

   Run `npm run build` at the repository root first, then
   `node tools/presentation/showcase.mjs`. */
/* global document, window */
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { serveDist, launchBrowser, openPage, makeConfig } from '../../tests/harness.mjs';
import { bridgePatch, studioPatch } from './fixtures.mjs';
import { app, folders, icons, pathOf, SONG } from './desk-kit.mjs';

globalThis.__readFile = (path) => readFileSync(path);
const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(here, '../../docs/presentation');
const fontPath = resolve(here, 'fonts/Inter.ttf');
const CLOCK = '2026-10-21T09:41:00Z';
const NOW = Date.parse(CLOCK) / 1000;
/** Measured, not estimated: see the file. */
const WEIGHT = JSON.parse(readFileSync(resolve(here, 'weight.json'), 'utf8'));
const brand = (name) => `data:image/svg+xml;base64,${readFileSync(resolve(here, `../../assets/brand/svg/${name}.svg`)).toString('base64')}`;
const widget = (name, style) => ({ id: `w-${name}`, kind: 'widget', widget: name, ...(style ? { style } : {}) });
const work = { id: 'grp-work', kind: 'group', name: 'Work', style: { color: '#6b69d6', glyph: 'zap' }, children: ['code', 'github', 'figma', 'notion', 'obsidian', 'claude', 'discord', 'telegram'].map((key) => app(key)) };

const sample = `(() => { const old = window.__TAURI__.core.invoke;
  window.__TAURI__.core.invoke = (cmd, args = {}) => {
    if (cmd === 'media_info') return Promise.resolve(${JSON.stringify(SONG)});
    if (cmd === 'open_apps') return Promise.resolve({ windows: [{ hwnd: 1, title: 'Design review', exe: ${JSON.stringify(pathOf('chrome'))} }, { hwnd: 2, title: 'Docs', exe: ${JSON.stringify(pathOf('chrome'))} }, { hwnd: 3, title: 'Spotify', exe: ${JSON.stringify(pathOf('spotify'))} }], pins: { 'app-chrome': [1, 2], 'app-spotify': [3] } });
    if (cmd === 'list_installed_apps') return Promise.resolve([{ name: '', items: ${JSON.stringify(['chrome', 'spotify', 'discord', 'figma', 'notion', 'obsidian', 'github', 'steam', 'blender', 'code', 'claude'].map((key) => ({ name: app(key).name, path: pathOf(key) })))} }]);
    if (cmd === 'device_batteries') return Promise.resolve([{ name: 'MX Master 3S', kind: 'mouse', level: 78, source: 'logitech' }, { name: 'MX Keys Mini', kind: 'keyboard', level: 18, source: 'logitech' }, { name: 'WH-1000XM5', kind: 'headset', level: 64, charging: true, source: 'bluetooth' }]);
    if (cmd === 'search_files') return Promise.resolve([]);
    return old(cmd, args);
  }; })();`;
const { srv, port } = await serveDist();
const browser = await launchBrowser();
const problems = [];
const camera = { newPage: (options) => browser.newPage({ ...options, deviceScaleFactor: 2, timezoneId: 'UTC' }) };
const init = bridgePatch(icons) + studioPatch(fontPath, { clock: CLOCK, frozen: true }) + sample + await folders(NOW);

/** One element of the real page, on a transparent ground. */
async function piece(name, file, cfg, viewport, selector, act = async () => {}) {
  const { page, errors } = await openPage(camera, port, file, { cfg: makeConfig({ captureVisible: true, language: 'en', autoHideMode: 'off', magnification: false, ...cfg }), viewport, initScript: init });
  await page.evaluate(() => document.fonts.ready);
  await page.addStyleTag({ content: 'html, body { background: transparent !important; } .dock-tip, .fluent-tip { display: none !important; } #notch-pill { translate: 0 -30px; }' });
  if (selector !== '#dock') await page.addStyleTag({ content: '#dock { opacity: 0 !important; }' });
  await page.mouse.move(1, 1); await page.waitForTimeout(700);
  await act(page);
  await page.waitForTimeout(800);
  const box = await page.locator(selector).first().boundingBox();
  const m = file === 'settings.html' ? 0 : 14; // its own shadow
  const x = Math.max(0, box.x - m), y = Math.max(0, box.y - m);
  const png = await page.screenshot({ omitBackground: true, clip: { x, y, width: box.width + m * 2, height: Math.min(box.height + m * 2, viewport.height - y) } });
  for (const error of errors) problems.push(`${name}: ${error}`);
  await page.close();
  return { src: `data:image/png;base64,${png.toString('base64')}`, width: box.width + m * 2 };
}
const click = (id) => async (page) => { await page.locator(`#dock > [data-id="${id}"]`).click(); await page.mouse.move(1, 1); };
const solid = { surfaceStyle: 'solid' };

const font = readFileSync(fontPath).toString('base64');
const css = `@font-face { font-family: Inter; src: url(data:font/ttf;base64,${font}) format('truetype'); font-weight: 100 900; }
  * { box-sizing: border-box; } html, body { margin: 0; overflow: hidden; } body { font-family: Inter, sans-serif; -webkit-font-smoothing: antialiased; }`;
async function render(file, width, height, body, type = 'jpeg') {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
  page.on('pageerror', (error) => problems.push(`${file}: ${error}`));
  await page.setContent(`<!doctype html><html><head><meta charset="utf-8"><style>${css}</style></head><body>${body}</body></html>`, { waitUntil: 'load' });
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: resolve(out, file), type, ...(type === 'jpeg' ? { quality: 90 } : {}) });
  await page.close();
}

try {
  const wide = [app('chrome'), app('spotify'), app('discord'), app('figma'), app('code'), { id: 's1', kind: 'separator' }, work, { id: 'downloads', kind: 'folder', name: 'Downloads', path: 'C:/Users/me/Downloads' }, { id: 's2', kind: 'separator' }, widget('clock'), widget('system', { metrics: ['cpu', 'ram'] }), widget('devices')];
  const shots = {};
  await Promise.all([
    ...['light', 'dark'].map(async (theme) => { shots[`dock-${theme}`] = await piece(`dock ${theme}`, 'index.html', { theme, ...solid, pinned: wide, iconSize: 52 }, { width: 1500, height: 240 }, '#dock'); }),
    (async () => { shots.group = await piece('group', 'index.html', { theme: 'light', ...solid, pinned: [app('chrome'), work] }, { width: 900, height: 620 }, '#stack', click('grp-work')); })(),
    (async () => { shots.list = await piece('list', 'index.html', { theme: 'light', ...solid, pinned: [app('chrome'), { id: 'd', kind: 'folder', name: 'Downloads', path: 'C:/Users/me/Downloads' }] }, { width: 900, height: 640 }, '#stack', click('d')); })(),
    (async () => { shots.photos = await piece('photos', 'index.html', { theme: 'dark', ...solid, pinned: [app('chrome'), { id: 't', kind: 'folder', name: 'Trip', path: 'C:/Users/me/Pictures/Trip' }] }, { width: 900, height: 640 }, '#stack', click('t')); })(),
  ]);
  await Promise.all([
    (async () => { shots.notch = await piece('notch', 'notch.html', { theme: 'dark', ...solid, autoHideMode: 'smart', notchMode: 'floating', notchVisibility: 'always', notchMusic: 'playing', notchLive: { hoverPreview: true }, pinned: [] }, { width: 420, height: 180 }, '#notch-pill', async (page) => {
      await page.evaluate(() => { for (const [provider, state] of [['claude', 'working'], ['codex', 'working']]) for (const cb of window.__listeners['booki://agent-activity'] || []) cb({ payload: { provider, state, since: Date.now() - 180000 } }); });
      await page.locator('#notch-pill').hover(); await page.waitForFunction(() => document.body.classList.contains('card') && !document.body.classList.contains('card-small'));
    }); })(),
    (async () => { shots.launcher = await piece('launcher', 'index.html', { theme: 'dark', ...solid, pinned: [app('chrome'), app('spotify')] }, { width: 900, height: 620 }, '#stack', async (page) => {
      await page.evaluate(() => { for (const cb of window.__listeners['booki://launcher'] || []) cb({ payload: null }); });
      await page.locator('#stack input').first().fill('15% of 80');
    }); })(),
    (async () => { shots.devices = await piece('devices', 'index.html', { theme: 'light', ...solid, pinned: [app('chrome'), widget('devices')] }, { width: 900, height: 620 }, '.system-widget-panel', click('w-devices')); })(),
...[['bar', '.sticky-preview'], ['styles', '.finish-grid'], ['accents', '.swatches']].map(async ([name, selector]) => {
      shots[name] = await piece(name, 'settings.html', { theme: 'light', pinned: wide }, { width: 860, height: 1500 }, selector, async (page) => { await page.getByRole('navigation').getByRole('button', { name: 'Appearance', exact: true }).click(); });
    }),
  ]);

  // The banner: the wordmark and the bar, nothing to read twice.
  for (const theme of ['light', 'dark']) {
    const light = theme === 'light';
    await render(`banner-${theme}.jpg`, 1600, 560, `<div style="position:absolute;inset:0;background:${light
      ? 'radial-gradient(760px 560px at 6% -10%, rgba(255,196,140,.9), transparent 70%), radial-gradient(820px 620px at 98% 0%, rgba(171,219,211,.95), transparent 70%), #f6f0e9'
      : 'radial-gradient(760px 560px at 6% -10%, rgba(150,84,46,.75), transparent 70%), radial-gradient(820px 620px at 98% 0%, rgba(20,92,96,.7), transparent 70%), #0f0e12'}"></div>
      <div style="position:relative;height:560px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:26px;color:${light ? '#1c1a1e' : '#f7f4ef'}">
        <img src="${brand(light ? 'logo' : 'logowhite')}" style="height:104px">
        <div style="font-size:30px;font-weight:500;letter-spacing:-.02em;opacity:.78">A calm dock for Windows that learns how you work</div>
        <img src="${shots[`dock-${theme}`].src}" style="width:1240px;margin-top:20px">
        <div style="display:flex;gap:14px;align-items:center;font-size:20px;font-weight:600;letter-spacing:-.01em;opacity:.72">${['Rust engine', `${WEIGHT.installerMB} MB to install`, 'Free and open source'].map((fact) => `<span>${fact}</span>`).join('<i style="width:5px;height:5px;border-radius:5px;background:#dfaa75"></i>')}</div>
      </div>`);
  }

  // The engine: what runs in Rust all day, and what it weighs.
  const does = ['Open windows', 'Music', 'Volume', 'Batteries', 'Do not disturb', 'Profiles', 'Reminders', 'Clipboard', 'File search', 'App updates', 'AI usage', 'What it learns'];
  const fact = (value, unit, text) => `<div style="flex:1;padding:30px 32px;border-radius:28px;background:#ffffff0d;border:1px solid #ffffff17">
      <div style="font-size:68px;font-weight:760;letter-spacing:-.045em;line-height:1">${value}<span style="font-size:30px;font-weight:650;letter-spacing:-.02em;margin-left:8px;opacity:.75">${unit}</span></div>
      <div style="margin-top:14px;font-size:20px;line-height:1.4;opacity:.66">${text}</div></div>`;
  await render('engine-en.jpg', 1920, 1000, `<div style="position:absolute;inset:0;background:radial-gradient(900px 700px at 0% 0%, rgba(150,84,46,.7), transparent 70%), radial-gradient(1000px 760px at 100% 0%, rgba(20,92,96,.7), transparent 70%), #0f0e12"></div>
    <div style="position:absolute;inset:0;padding:84px 100px;color:#f7f4ef;display:flex;flex-direction:column">
      <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:60px">
        <div><div style="font-size:92px;line-height:.98;font-weight:770;letter-spacing:-.045em">A Rust engine.<br><span style="color:#dfaa75">Light by design.</span></div></div>
        <div style="width:760px;display:flex;flex-wrap:wrap;gap:12px;justify-content:flex-end;padding-top:12px">${does.map((what) => `<span style="padding:11px 20px;border-radius:40px;background:#ffffff12;border:1px solid #ffffff1f;font-size:20px;font-weight:560">${what}</span>`).join('')}</div>
      </div>
      <p style="margin:34px 0 0;width:1180px;font-size:27px;line-height:1.45;opacity:.76">Rust does the watching and wakes up only when Windows says something changed. The interface paints it, and rests while the dock is hidden.</p>
      <img src="${shots['dock-dark'].src}" style="width:1180px;margin:44px auto 40px">
      <div style="display:flex;gap:22px;margin-top:auto">${fact(WEIGHT.installerMB, 'MB', 'The whole installer. Nothing else to add.')}${fact(WEIGHT.engineMB, 'MB', 'Memory of the Rust engine, with everything it follows.')}${fact(WEIGHT.idleCpu, '%', 'Processor used with the dock tucked away.')}</div>
    </div>`);

  const card = (x, y, w, h, title, text, shot, place, dark = false) => `<div style="position:absolute;left:${x}px;top:${y}px;width:${w}px;height:${h}px;border-radius:32px;overflow:hidden;background:${dark ? 'radial-gradient(520px 420px at 100% 0%, rgba(24,92,96,.6), transparent 70%), radial-gradient(460px 380px at 0% 100%, rgba(140,78,44,.5), transparent 70%), #151418' : '#ffffffb8'};border:1px solid ${dark ? '#ffffff14' : '#fff'};color:${dark ? '#f7f4ef' : '#1c1a1e'}">
      <div style="position:absolute;left:34px;top:30px;right:34px;z-index:2"><div style="font-size:33px;font-weight:750;letter-spacing:-.035em">${title}</div><div style="margin-top:8px;max-width:430px;font-size:19px;line-height:1.4;opacity:.66">${text}</div></div>
      <img src="${shot.src}" style="position:absolute;${place}"></div>`;
  await render('features-en.jpg', 1920, 1560, `<div style="position:absolute;inset:0;background:radial-gradient(1000px 800px at 0% 0%, rgba(255,196,140,.8), transparent 70%), radial-gradient(1000px 800px at 100% 6%, rgba(171,219,211,.95), transparent 70%), radial-gradient(1100px 700px at 50% 110%, rgba(249,216,181,.8), transparent 70%), #f4efe9"></div>
    ${card(50, 50, 592, 710, 'Groups', 'Their own colour and icon. Start typing to find something inside.', shots.group, 'left:50%;translate:-50%;top:196px;width:570px')}
    ${card(664, 50, 592, 710, 'Folders', 'By date, as icons or as a gallery. Each folder remembers.', shots.list, 'left:50%;translate:-50%;top:160px;width:540px')}
    ${card(1278, 50, 592, 710, 'Photos', 'A folder of pictures opens as one.', shots.photos, 'left:50%;translate:-50%;top:160px;width:540px', true)}
    ${card(50, 782, 592, 330, 'A notch that waits', 'Opens when you stop on it, and learns when not to.', shots.notch, 'left:50%;translate:-50%;bottom:4px;width:520px', true)}
    ${card(50, 1134, 592, 376, 'Launcher', 'Apps, files, sums and actions.', shots.launcher, 'left:50%;translate:-50%;top:126px;width:540px', true)}
    ${card(664, 782, 592, 728, 'Live widgets', 'The battery of every device, music, weather, focus, notes, clipboard and more.', shots.devices, 'left:50%;translate:-50%;top:180px;width:540px')}
    ${card(1278, 782, 592, 728, 'Yours', 'Taskbar, glass or solid, any accent, any edge of any screen.', shots.bar, 'left:34px;top:180px;width:524px;border-radius:14px')}
    <img src="${shots.styles.src}" style="position:absolute;left:1312px;top:1124px;width:524px"><img src="${shots.accents.src}" style="position:absolute;left:1312px;top:1356px;width:524px">`);
  console.log('Rendered banner, engine and features');
} finally { await browser.close(); srv.close(); }
if (problems.length) { console.error(problems.join('\n')); process.exitCode = 1; }
