/* Shared harness for the dock smoke tests.

   Booki's three windows are plain pages that talk to Rust over `window.__TAURI__`.
   Serving `dist/` and injecting a fake bridge therefore exercises the real
   rendering, layout and event wiring — which is where every bug this suite
   guards against actually lived (widget geometry, hide logic, null derefs).

   Run `npm run build` first; these tests read `dist/` and refuse a stale one. */
import http from "node:http";
import { readFileSync, existsSync, readdirSync, statSync } from "node:fs";
import { extname, join, dirname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const HERE = dirname(fileURLToPath(import.meta.url));
const APP_VERSION = JSON.parse(readFileSync(join(HERE, "..", "package.json"), "utf8")).version;
export const DIST = resolve(HERE, "..", "dist");

const MIME = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".json": "application/json",
};

export function assertBuilt() {
  if (!existsSync(join(DIST, "index.html"))) {
    throw new Error("dist/ is missing — run `npm run build` before `npm test`.");
  }
  assertFresh();
}

/* A stale dist/ makes every browser test check yesterday's code and pass.
   Compare the build time with the newest input instead of rebuilding here,
   which would make each test file pay for a full Vite build.
   BOOKI_ALLOW_STALE_DIST=1 skips the check. */
const ROOT = resolve(HERE, "..");
let freshChecked = false;
function newestMtime(path) {
  const stat = statSync(path, { throwIfNoEntry: false });
  if (!stat) return 0;
  if (!stat.isDirectory()) return stat.mtimeMs;
  let newest = 0;
  for (const name of readdirSync(path)) newest = Math.max(newest, newestMtime(join(path, name)));
  return newest;
}
function assertFresh() {
  if (freshChecked || process.env.BOOKI_ALLOW_STALE_DIST === "1") return;
  const built = statSync(join(DIST, "index.html"), { throwIfNoEntry: false })?.mtimeMs;
  if (!built) return; // assertBuilt reports a missing build
  const inputs = ["src", "assets", "vite.config.js"].map((p) => join(ROOT, p));
  const newest = Math.max(...inputs.map(newestMtime));
  if (newest > built + 1000) {
    throw new Error("dist/ is older than src/ — run `npm run build` before `npm test` (or set BOOKI_ALLOW_STALE_DIST=1).");
  }
  freshChecked = true;
}

export async function serveDist() {
  if (existsSync(join(DIST, "index.html"))) assertFresh();
  const srv = http.createServer((req, res) => {
    // Resolve the request inside dist/ and prove it stayed there.
    //
    // The old guard was `p.startsWith(DIST)`, which is a prefix test on a
    // string rather than on a path: `../../etc/passwd` was caught, but a
    // sibling directory named `dist-anything` passed it cleanly, because its
    // path really does start with those letters. Comparing against
    // `DIST + sep` is the difference between "inside dist" and "spelled like
    // dist". Containment is also checked before touching the filesystem, so a
    // rejected path is never stat'd.
    //
    // This server only ever listens on localhost during `npm test` and serves
    // a build directory, so nothing here was reachable by an attacker — but a
    // containment check that does not check containment is worth fixing where
    // it is written, not where it happens to be harmless.
    const rel = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
    const p = resolve(DIST, `.${rel === "/" ? "/index.html" : rel}`);
    if ((p !== DIST && !p.startsWith(DIST + sep)) || !existsSync(p)) {
      res.writeHead(404);
      res.end();
      return;
    }
    res.writeHead(200, { "content-type": MIME[extname(p)] || "application/octet-stream" });
    res.end(readFileSync(p));
  });
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  return { srv, port: srv.address().port };
}

/** Config the fake backend hands back. Always onboarded, so no coach overlay. */
export function makeConfig(overrides = {}) {
  return {
    onboarded: true,
    settingsIntroSeen: true,
    seenVersion: "99.0.0",
    edge: "bottom",
    monitor: -1,
    iconSize: 48,
    spacing: 10,
    zoom: 1.35,
    autoHideMode: "off",
    notchTrigger: "click",
    notchMode: "attached",
    notchPosition: "center",
    notchPeek: true,
    notchScale: 1,
    surfaceStyle: "acrylic",
    theme: "dark",
    accent: "#dfaa75",
    edgeGap: 48,
    materialStrength: 55,
    labels: true,
    showLabels: true,
    indicators: true,
    magnify: true,
    magnification: true,
    language: "en",
    hideInFullscreen: true,
    pinned: [],
    ...overrides,
  };
}

/** One tile of every kind, so a geometry regression anywhere shows up. */
export const ALL_WIDGETS = [
  "clock",
  "calendar",
  "weather",
  "system",
  "battery",
  "media",
  "volume",
  "notes",
  "clipboard",
  "focus",
  "collector",
  "updates",
  "lighting",
];

export function everyKindPinned() {
  return [
    { id: "app1", kind: "app", name: "One", path: "C:/one.exe" },
    { id: "app2", kind: "app", name: "Two", path: "C:/two.exe" },
    { id: "sep1", kind: "separator" },
    {
      id: "grp1",
      kind: "group",
      name: "Group",
      children: [{ id: "kid1", kind: "app", name: "Kid", path: "C:/kid.exe" }],
    },
    ...ALL_WIDGETS.map((w) => ({
      id: `w-${w}`,
      kind: "widget",
      widget: w,
      ...(w === "notes" ? { style: { note: "a note" } } : w === "system" ? { style: { metrics: ["cpu", "ram", "disk", "net"] } } : {}),
    })),
  ];
}

/* What Rust's app_shelf answers, from the lists a test gives for what is
   installed, open and used most. */
async function shelfOf(ask, refresh) {
  const key = (path) => path.toLowerCase().replaceAll("\\", "/");
  const [groups, open, used] = await Promise.all([ask("list_installed_apps", { refresh }), Promise.resolve(ask("list_windows")).catch(() => []), Promise.resolve(ask("frequent_apps", { limit: 50 })).catch(() => [])]);
  const apps = new Map();
  const put = (name, path) => { if (!apps.has(key(path))) apps.set(key(path), { name, path, key: key(path), tool: /(powershell|cmd|screensketch)/i.test(path), open: false }); return apps.get(key(path)); };
  for (const item of (groups || []).flatMap((group) => group.items)) put(item.name, item.path);
  for (const window of open || []) if (window.exe) put(window.app || window.exe.split(/[\\/]/).pop().replace(/\.exe$/i, ""), window.exe).open = true;
  (used || []).forEach((app, place) => { put(app.name, app.path).used = place; });
  return { apps: [...apps.values()].sort((a, b) => a.name.localeCompare(b.name)), keys: {} };
}

/* The fake bridge. `stats` lets a test drive edge cases — most importantly
   battery < 0, which is what a desktop PC reports and what used to throw. */
function bridgeSource(cfg, { stats = {} } = {}) {
  const sys = {
    cpu: 33,
    mem: 50,
    mem_used_mb: 4000,
    mem_total_mb: 16000,
    disk: 20,
    disk_used_gb: 50,
    disk_total_gb: 250,
    net_down_kbps: 5,
    net_up_kbps: 1,
    uptime_secs: 7200,
    battery: 62,
    charging: false,
    ...stats,
  };
  return `
    let storedConfig = ${JSON.stringify(cfg)};
    const noteDrafts = JSON.parse(sessionStorage.getItem("mock-note-drafts") || "{}");
    const shelfOf = ${shelfOf};
    window.__bookiErrors = [];
    window.__listeners = {};
    window.__TAURI__ = {
      core: {
        invoke: (cmd, args = {}) => {
          switch (cmd) {
            case "read_note_draft": return Promise.resolve(noteDrafts[args.id] ?? null);
            case "write_note_draft": noteDrafts[args.id] = args.text; sessionStorage.setItem("mock-note-drafts", JSON.stringify(noteDrafts)); return Promise.resolve();
            case "clear_note_draft": if (noteDrafts[args.id] === args.expected) delete noteDrafts[args.id]; sessionStorage.setItem("mock-note-drafts", JSON.stringify(noteDrafts)); return Promise.resolve();
            case "app_version": return Promise.resolve(${JSON.stringify(APP_VERSION)});
            case "get_config": return Promise.resolve(structuredClone(storedConfig));
            case "save_config": storedConfig = structuredClone(args.patch ? { ...storedConfig, ...args.patch } : args.config); return Promise.resolve(structuredClone(storedConfig));
            case "system_stats": return Promise.resolve(${JSON.stringify(sys)});
            case "battery_status": return Promise.resolve([${JSON.stringify(sys.battery)}, ${JSON.stringify(!!sys.charging)}]);
            case "volume_info": return Promise.resolve([40, false]);
            case "media_info": return Promise.resolve(null);
            case "clipboard_summary": return Promise.resolve({ count: 2, preview: "copied text" });
            case "clipboard_history": return Promise.resolve([]);
            case "list_windows": case "running_windows": return Promise.resolve([]);
            case "trash_count": return Promise.resolve(0);
            case "trash_is_empty": return Promise.resolve(true);
            case "app_icon": case "image_data_uri": case "file_thumbnail": return Promise.resolve("");
            case "list_monitors":
              return Promise.resolve([{ index: 0, name: "D1", x: 0, y: 0, w: 1920, h: 1080, primary: true }]);
            case "list_installed_apps": case "profile_list": case "profile_deleted": case "recent_files": case "app_recent_items": return Promise.resolve([]);
            case "profile_apply": return Promise.resolve(structuredClone(storedConfig));
            case "activity_list": return Promise.resolve(structuredClone(window.__activity ||= []));
            case "activity_add": (window.__activity ||= []).unshift({ id: Date.now(), at: Date.now(), undone: false, ...structuredClone(args.entry) }); return Promise.resolve();
            case "suggestion": case "suggestion_dismiss": case "suggestions_restore": return Promise.resolve(null);
            case "learned": return Promise.resolve({ days: 0, hours: [], pairs: [], dismissed: 0 });
            case "assistant_status": return Promise.resolve({ hasKey: !!window.__assistant });
            case "assistant_quota": case "assistant_models": return Promise.resolve([]);
            case "assistant_sends": return Promise.resolve({ dock: [], available: [], settings: {} });
            case "hotkeys_refused": return Promise.resolve([]);
            case "app_shelf": return shelfOf((cmd, args) => window.__TAURI__.core.invoke(cmd, args), args.refresh);
            case "recent_files_for": return Promise.resolve(null);
            case "get_autostart": return Promise.resolve(false);
            case "take_pending_tab": return Promise.resolve(null);
            case "take_pending_changelog": return Promise.resolve(false);
            case "check_update": return Promise.resolve(null);
            case "dock_cover_workarea":
              return Promise.resolve({ x: 0, y: 0, w: window.innerWidth, h: window.innerHeight });
            default: return Promise.resolve(null);
          }
        },
      },
      event: {
        // Keep the handlers so a test can push a backend event (occlusion,
        // fullscreen, notch click) through the real listener path.
        listen: (name, cb) => {
          (window.__listeners[name] ||= []).push(cb);
          return Promise.resolve(() => {});
        },
        emit: () => Promise.resolve(),
      },
      window: {
        getCurrentWindow: () => ({
          destroy: () => window.__TAURI__.core.invoke('plugin:window|destroy', { label: 'settings' }),
          hide: () => window.__TAURI__.core.invoke('plugin:window|hide', { label: 'settings' }),
          onCloseRequested: (cb) => { window.__nativeCloseRequested = cb; return Promise.resolve(() => { delete window.__nativeCloseRequested; }); },
          setSize: () => Promise.resolve(),
          setPosition: () => Promise.resolve(),
          innerSize: () => Promise.resolve({ width: window.innerWidth, height: window.innerHeight }),
        }),
      },
    };
  `;
}

/** Open a Booki page with the fake backend and collect any JS error. */
export async function openPage(browser, port, page_ = "index.html", { cfg, viewport, stats, locale, initScript = '' } = {}) {
  const page = await browser.newPage({
    viewport: viewport || { width: 1600, height: 400 },
    ...(locale ? { locale } : {}),
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e.stack || e)));
  page.on("console", (m) => {
    if (m.type() === 'warning' && m.text().startsWith('[booki] unknown icon:')) {
      errors.push(m.text()); return;
    }
    if (m.type() !== "error") return;
    const text = m.text();
    // A missing favicon is not a product defect and would drown the signal.
    if (text.includes("favicon") || text.includes("404")) return;
    errors.push(`console: ${text}`);
  });
  // Append in the same script so command overrides run after the fake bridge
  // and before application boot, without depending on init-script ordering.
  await page.addInitScript(bridgeSource(cfg || makeConfig(), { stats }) + '\n' + initScript);
  await page.goto(`http://127.0.0.1:${port}/${page_}`);
  await waitForBoot(page, page_);
  return { page, errors };
}

/* Wait until the page has booted instead of a fixed 1.2 s. Settings is ready
   once the first config read has rendered a page (or the load error). The
   dock is ready once its slide-in class is gone and its 800 ms first-run and
   changelog timer, which can save config, has run. A page that does not report
   ready in 1.2 s, and the notch, which has no boot marker, keep the old wait. */
const BOOT_READY = {
  "index.html": () => performance.now() > 1000 && !document.body.classList.contains("booting") && !document.body.classList.contains("boot-animate") && !!document.getElementById("dock"),
  "settings.html": () => !!document.querySelector(".settings:not([aria-busy]) .page"),
};
async function waitForBoot(page, name) {
  const ready = BOOT_READY[name.split("?")[0]];
  if (!ready) { await page.waitForTimeout(1200); return; }
  try {
    await page.waitForFunction(ready, undefined, { timeout: 1200, polling: 25 });
    // Two frames so layout and effects queued on mount settle.
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    await page.waitForTimeout(100);
  } catch { /* not ready within the old budget: carry on as before */ }
}

/* Prefer a browser the environment already provides (BOOKI_CHROMIUM, or the
   preinstalled one in this dev container) and otherwise let Playwright resolve
   the copy it downloaded, so the same suite runs locally and in CI. */
export async function launchBrowser() {
  const candidates = [process.env.BOOKI_CHROMIUM, "/opt/pw-browsers/chromium"].filter(Boolean);
  const executablePath = candidates.find((p) => existsSync(p));
  return chromium.launch(executablePath ? { executablePath } : {});
}

/** Geometry of every tile on the bar, plus the bar's own box. */
export async function measureTiles(page) {
  return page.evaluate(() => {
    const dock = document.getElementById("dock");
    const d = dock.getBoundingClientRect();
    const tiles = [...dock.querySelectorAll(".tile")].map((el) => {
      const r = el.getBoundingClientRect();
      return {
        id: el.dataset.id || null,
        widget: el.dataset.widget || null,
        kind: el.classList.contains("widget") ? "widget" : "tile",
        w: Math.round(r.width * 100) / 100,
        h: Math.round(r.height * 100) / 100,
        top: Math.round(r.top * 100) / 100,
        left: Math.round(r.left * 100) / 100,
      };
    });
    return {
      dock: {
        w: Math.round(d.width * 100) / 100,
        h: Math.round(d.height * 100) / 100,
      },
      tiles,
    };
  });
}

/* Does any widget's inner art (ring gauge / preview icon square) stick out of
   the card that clips it? `.w-card` has overflow:hidden, so overflow here means
   silently sliced artwork on screen. */
export async function measureArtOverflow(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".tile.widget")]
      .map((tile) => {
        const card = tile.querySelector(".w-card");
        const art = tile.querySelector(".w-ring, .w-pv-ico");
        if (!card || !art) return null;
        const cs = getComputedStyle(card);
        const inner =
          card.getBoundingClientRect().height -
          parseFloat(cs.paddingTop) -
          parseFloat(cs.paddingBottom) -
          parseFloat(cs.borderTopWidth) -
          parseFloat(cs.borderBottomWidth);
        const artH = art.getBoundingClientRect().height;
        return {
          widget: tile.dataset.widget,
          art: Math.round(artH * 100) / 100,
          box: Math.round(inner * 100) / 100,
          overflow: Math.round((artH - inner) * 100) / 100,
        };
      })
      .filter(Boolean)
  );
}

/** Playwright's injected predicate poller treats a Promise as truthy. Await
 * asynchronous native reads in Node instead, so persistence checks can fail. */
export async function waitForAsyncCondition(page, predicate, argument, { timeout = 5000, polling = 50 } = {}) {
  const deadline = performance.now() + timeout;
  do {
    if (await page.evaluate(predicate, argument)) return;
    await page.waitForTimeout(polling);
  } while (performance.now() < deadline);
  throw new Error(`Asynchronous condition did not become true within ${timeout}ms`);
}
