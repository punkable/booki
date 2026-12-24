/* Thin wrapper over the Tauri bridge with browser fallbacks, so the UI can be
   previewed with `vite` in a normal browser during development. */

import { createAsyncCache } from "./dock/async-cache.js";
import { version as appVersion } from "../package.json";
import { startDrag } from "@crabnebula/tauri-plugin-drag";

const T = typeof window !== "undefined" ? window.__TAURI__ : undefined;
export const isTauri = !!(T && T.core);

// ── Demo data used only when running outside Tauri (browser preview) ──
const DEMO_CONFIG = {
  pinned: [
    { id: "a", name: "Explorer", path: "C:/Windows/explorer.exe", args: [], kind: "app" },
    { id: "b", name: "Edge", path: "C:/Program Files/Edge/msedge.exe", args: [], kind: "app" },
    { id: "c", name: "Terminal", path: "C:/Windows/System32/wt.exe", args: [], kind: "app" },
    { id: "s1", name: "", path: "", args: [], kind: "separator" },
    { id: "d", name: "Notepad", path: "C:/Windows/notepad.exe", args: [], kind: "app" },
    { id: "e", name: "Photos", path: "C:/Apps/photos.exe", args: [], kind: "app" },
    { id: "f", name: "Music", path: "C:/Apps/music.exe", args: [], kind: "app" },
    { id: "g", name: "Proyectos", path: "C:/Users/Proyectos", args: [], kind: "folder" },
    { id: "w1", name: "Reloj", path: "", args: [], kind: "widget", widget: "clock" },
    { id: "w2", name: "CPU", path: "", args: [], kind: "widget", widget: "cpu" },
    { id: "w3", name: "Notas", path: "", args: [], kind: "widget", widget: "notes", style: { note: "Comprar leche y huevos" } },
    { id: "w4", name: "Portapapeles", path: "", args: [], kind: "widget", widget: "clipboard" },
    {
      id: "grp", name: "Diseño", path: "", args: [], kind: "group",
      children: [
        { id: "c1", name: "Photos", path: "C:/Apps/photos.exe", args: [], kind: "app" },
        { id: "c2", name: "Music", path: "C:/Apps/music.exe", args: [], kind: "app" },
        { id: "c3", name: "Editor", path: "C:/Apps/editor.exe", args: [], kind: "app", icon: "lib:palette:badge" },
      ],
    },
  ],
  edge: "bottom",
  accent: "#dfaa75",
  theme: "system",
  colorSource: "custom",
  iconSize: 36,
  magnification: false,
  zoom: 1.25,
  spacing: 6,
  cornerRadius: 12,
  showLabels: true,
  showIndicators: true,
  autoHide: false,
  autoHideMode: "smart",
  hideInFullscreen: true,
  dockEngine: "rust",
  autoHideDelay: 650,
  notchPosition: "center",
  surfaceStyle: "glass",
  surfaceTint: "",
  surfaceColor: "auto",
  alwaysOnTop: true,
  magnifyStyle: "smooth",
  hotkey: "",
  launcherHotkey: "Ctrl+Alt+Space",
  monitor: -1,
  materialStrength: 60,
  autostart: false,
  language: "system",
  notchTrigger: "click",
  notchVisibility: "auto",
  notchAgents: true,
  compact: false,
  onboarded: true,
  settingsIntroSeen: true,
  lastProfile: "",
  profileRules: { enabled: false, monitorProfile: "", scheduleProfile: "", scheduleFrom: "09:00", scheduleTo: "18:00", scheduleDays: [1, 2, 3, 4, 5], otherProfile: "" },
  appNotices: { enabled: false, showText: true, badges: false, apps: [] },
  edgeGap: 12,
  taskbarFollow: true,
  taskbarSettleMs: 1000,
  taskbarHoldWhileHover: true,
  focusIfRunning: true,
  notchMode: "smart",
  clipboardPersist: false,
  clipboardRetentionDays: 7,
  clipboardHistoryLimit: 60,
  clipboardSensitiveGuard: true,
  clipboardImages: true,
  clipboardCompact: false,
  captureVisible: false,
  pluginTerms: 0,
  ignoredUpdates: [],
  backupFolder: "",
};
let demoConfig = structuredClone(DEMO_CONFIG);
let demoTrashItems = 2; // browser demo: pretend the bin has something in it
let demoVolume = { pct: 55, muted: false };
let demoBluetooth = true;
let demoClipboard = [
  { id: 2, text: "https://example.com/informe-final.pdf", ts: Date.now() - 60000 },
  { id: 1, text: "Reunión de equipo — jueves 10:00", ts: Date.now() - 300000 },
];
const demoDeletedProfiles = {};
let demoProfiles = { Trabajo: structuredClone(DEMO_CONFIG) };

const mockNoteDrafts = new Map();
async function mockInvoke(cmd, args) {
  switch (cmd) {
    case "read_note_draft": return mockNoteDrafts.get(args.id) ?? null;
    case "write_note_draft": mockNoteDrafts.set(args.id, args.text); return null;
    case "clear_note_draft": if (mockNoteDrafts.get(args.id) === args.expected) mockNoteDrafts.delete(args.id); return null;

    case "get_config":
      return structuredClone(demoConfig);
    case "save_config":
      demoConfig = args.patch ? { ...demoConfig, ...structuredClone(args.patch) } : structuredClone(args.config);
      return structuredClone(demoConfig);
    case "app_icon":
    case "image_data_uri":
      return null; // browser can't read native icons → UI falls back to letter tile
    case "launch_app":
      console.info("[demo] launch", args);
      return null;
    case "list_windows":
      return [];
    case "open_apps":
      return { windows: [], pins: {} };
    case "app_version":
      return appVersion;
    case "reset_config":
      demoConfig = structuredClone(DEMO_CONFIG);
      return structuredClone(demoConfig);
    case "list_monitors":
      return [
        { index: 0, name: "Pantalla principal", x: 0, y: 0, w: 1920, h: 1080, primary: true },
        { index: 1, name: "Pantalla 2", x: 1920, y: 0, w: 1920, h: 1080, primary: false },
      ];
    case "get_autostart":
      return demoConfig.autostart;
    case "is_dir":
      return false;
    case "set_hit_rects":
    case "set_notch_hit_rects":
    case "notch_toast":
    case "notch_toast_dismiss":
    case "open_with":
      return null;
    case "file_thumbnail":
      return null;
    case "copy_text":
      return true;
    case "recent_files_for":
    case "app_recent_items":
      return [];
    case "notify":
      // Browser preview has no Windows toasts; the caller handles the error.
      throw new Error("toasts are unavailable: Windows only");
    case "clipboard_count":
      return demoClipboard.length;
    case "clipboard_summary":
      return { count: demoClipboard.length, preview: demoClipboard[0]?.text || null };
    case "clipboard_history":
      return demoClipboard.slice(0, args.limit || 60);
    case "clipboard_copy":
      demoClipboard = [
        { id: Date.now(), text: args.text, ts: Date.now() },
        ...demoClipboard.filter((e) => e.text !== args.text),
      ].slice(0, 60);
      return true;
    case "search_files": return [{ path: "C:\\Users\\me\\Documents\\Informe.pdf", name: "Informe.pdf", place: "C:\\Users\\me\\Documents", is_dir: false }];
    case "quick_action": return null;
    case "clipboard_image": return "";
    case "clipboard_copy_image": return true;
    case "clipboard_delete":
      demoClipboard = demoClipboard.filter((e) => e.id !== args.id);
      return null;
    case "clipboard_favorite":
      demoClipboard = demoClipboard.map((e) => e.id === args.id ? { ...e, favorite: !!args.favorite } : e);
      return null;
    case "clipboard_private":
      demoClipboard = demoClipboard.map((e) => e.id === args.id ? { ...e, private: !!args.private } : e);
      return null;
    case "clipboard_clear":
      demoClipboard = [];
      return null;
    case "list_dir": {
      const terms = (args.query || "").toLowerCase().split(/\s+/).filter(Boolean);
      const rows = [
        { name: "Documentos", path: "C:/Users/me/Doc", is_dir: true },
        { name: "informe.pdf", path: "C:/Users/me/informe.pdf", is_dir: false },
        { name: "notas.txt", path: "C:/Users/me/notas.txt", is_dir: false },
      ].filter(row => terms.every(term => row.name.toLowerCase().includes(term)));
      rows.sort((a,b) => Number(b.is_dir)-Number(a.is_dir) || (args.order === "name-desc" ? b.name.localeCompare(a.name) : a.name.localeCompare(b.name)));
      return rows.slice(args.offset || 0, (args.offset || 0) + (args.limit || 80));
    }
    case "frequent_apps":
      return [];
    case "app_shelf": {
      const groups = await mockInvoke("list_installed_apps", args);
      return { apps: groups.flatMap((group) => group.items).map(({ name, path }) => ({ name, path, key: path.toLowerCase(), tool: false, open: false })), keys: {} };
    }
    case "list_installed_apps":
      return [
        {
          name: "Microsoft Office",
          items: [
            { name: "Word", path: "C:/Apps/Office/Word.lnk", is_dir: false },
            { name: "Excel", path: "C:/Apps/Office/Excel.lnk", is_dir: false },
            { name: "PowerPoint", path: "C:/Apps/Office/PowerPoint.lnk", is_dir: false },
          ],
        },
        {
          name: "",
          items: [
            { name: "Microsoft Edge", path: "C:/Program Files/Edge/msedge.lnk", is_dir: false },
            { name: "Spotify", path: "C:/Apps/Spotify.lnk", is_dir: false },
            { name: "Visual Studio Code", path: "C:/Apps/Code.lnk", is_dir: false },
            { name: "WhatsApp", path: "C:/Apps/WhatsApp.lnk", is_dir: false },
          ],
        },
      ];
    case "set_autostart":
      demoConfig.autostart = !!(args && args.enabled);
      console.info("[demo]", cmd, args);
      return null;
    case "take_pending_changelog":
      return false;
    case "open_settings_tab":
    case "take_pending_tab":
      return null;
    case "paths_exist":
      // Demo: pretend one path is missing so the reassign UI can be seen.
      return ((args && args.paths) || []).map((p) => !/photos/i.test(p));
    case "trash_paths":
      demoTrashItems += ((args && args.paths) || []).length;
      return null;
    case "trash_count":
      return demoTrashItems;
    case "empty_trash":
      demoTrashItems = 0;
      return null;
    case "recent_files":
      return [
        { name: "Notas de la reunión", path: "C:/demo/Notas.docx" },
        { name: "Presupuesto 2026", path: "C:/demo/Presupuesto.xlsx" },
        { name: "captura", path: "C:/demo/captura.png" },
      ].slice(0, (args && args.limit) || 12);
    case "app_notices_access": return "allowed";
    case "app_notice_sources": return [{ id: "Slack", name: "Slack" }, { id: "WhatsApp", name: "WhatsApp" }];
    case "app_notice_done": return null;
    case "media_info":
      return { title: "Capybara Groove", artist: "Los Roedores", playing: true, thumb: null, art_id: "", position_ms: 72000, duration_ms: 214000, can_seek: true, source: "" };
    case "media_seek": return true;
    case "battery_status": return [78, false];
    case "dnd_state": return false;
    case "media_toggle":
    case "media_next":
    case "media_prev":
      return true;
    case "volume_info":
      return [demoVolume.pct, demoVolume.muted];
    case "wifi_status":
      return { adapter: true, connected: true, ssid: "Home", signal: 82 };
    case "wifi_networks":
      return [{ ssid: "Home", signal: 82 }, { ssid: "Cafe", signal: 55 }, { ssid: "Office", signal: 31 }];
    case "bluetooth_state":
      return demoBluetooth;
    case "bluetooth_set":
      demoBluetooth = !!(args && args.on);
      return demoBluetooth;
    case "volume_set":
      demoVolume.pct = Math.max(0, Math.min(100, (args && args.pct) || 0));
      if (demoVolume.pct > 0) demoVolume.muted = false;
      return null;
    case "volume_mute":
      demoVolume.muted = !demoVolume.muted;
      return demoVolume.muted;
    case "app_identities": return {};
    case "clear_app_usage": return null;
    case "profile_list":
      return Object.keys(demoProfiles).sort();
    case "profile_save":
      if (demoProfiles[args.name] && !args.overwrite) throw new Error("BOOKI_PROFILE_EXISTS");
      demoConfig.lastProfile = (args && args.name) || "Perfil";
      demoProfiles[demoConfig.lastProfile] = structuredClone(demoConfig);
      return null;
    case "profile_apply": {
      const { profileRules: rules, appNotices: notices } = demoConfig;
      demoConfig = structuredClone(demoProfiles[(args && args.name) || ""] || demoConfig);
      demoConfig.lastProfile = (args && args.name) || "";
      demoConfig.profileRules = rules;
      demoConfig.appNotices = notices;
      return structuredClone(demoConfig);
    }
    case "profile_preview": {
      const config = demoProfiles[args.name];
      if (!config) throw new Error("Profile not found");
      return { config: structuredClone(config), recovered: false };
    }
    case "profile_rename":
      if (demoProfiles[args.newName]) throw new Error("BOOKI_PROFILE_EXISTS");
      demoProfiles[args.newName] = { ...structuredClone(demoProfiles[args.name]), lastProfile: args.newName };
      delete demoProfiles[args.name];
      if (demoConfig.lastProfile === args.name) demoConfig.lastProfile = args.newName;
      return null;
    case "profile_duplicate":
      if (demoProfiles[args.newName]) throw new Error("BOOKI_PROFILE_EXISTS");
      demoProfiles[args.newName] = { ...structuredClone(demoProfiles[args.name]), lastProfile: args.newName };
      return null;
    case "profile_deleted":
      return Object.entries(demoDeletedProfiles).map(([token, record]) => ({ token, name: record.name }));
    case "profile_restore": {
      const record = demoDeletedProfiles[args.token];
      if (!record) throw new Error("BOOKI_PROFILE_INVALID_RECOVERY");
      if (demoProfiles[record.name]) throw new Error("BOOKI_PROFILE_EXISTS");
      demoProfiles[record.name] = record.config;
      delete demoDeletedProfiles[args.token];
      return record.name;
    }
    case "profile_delete": {
      const name = args.name, token = String(Date.now());
      if (!demoProfiles[name]) throw new Error("Profile not found");
      demoDeletedProfiles[token] = { name, config: demoProfiles[name] };
      delete demoProfiles[name];
      return token;
    }
    case "open_location":
    case "set_hotkey":
    case "apply_hotkeys":
    case "move_paths":
    case "set_material":
      console.info("[demo]", cmd, args);
      return null;
    case "fetch_favicon":
      return null; // browser demo can't fetch; the UI falls back to a letter tile
    // Booki's own usage is only measured in the app; the browser preview
    // shows nothing rather than a made-up figure.
    case "app_usage":
      return null;
    case "system_stats": {
      const r = (a, b) => a + Math.random() * (b - a);
      return {
        cpu: r(4, 38),
        mem: r(40, 70),
        mem_used_mb: Math.round(r(6000, 11000)),
        mem_total_mb: 16384,
        net_down_kbps: Math.round(r(0, 1500)),
        net_up_kbps: Math.round(r(0, 400)),
        disk: r(45, 80),
        disk_used_gb: Math.round(r(200, 400)),
        disk_total_gb: 512,
        uptime_secs: Math.round(r(3600, 200000)),
        battery: Math.round(r(20, 100)),
        charging: Math.random() > 0.5,
      };
    }
    case "dock_cover_workarea":
      return [window.screen.availWidth, window.screen.availHeight];
    case "sync_context_menu":
      return null;
    case "known_folders":
      return [
        ["desktop", "C:/Users/demo/Desktop"],
        ["documents", "C:/Users/demo/Documents"],
        ["downloads", "C:/Users/demo/Downloads"],
        ["pictures", "C:/Users/demo/Pictures"],
        ["videos", "C:/Users/demo/Videos"],
        ["music", "C:/Users/demo/Music"],
      ];
    // Browser preview only: a fixed city and forecast, never a network call.
    case "weather_search":
      return [{ name: "Santiago", admin1: "Región Metropolitana", country: "Chile", latitude: -33.45, longitude: -70.66 }];
    case "weather_current":
      return { temperature_2m: 21.6, weather_code: 2, temperature_max: 24, temperature_min: 12 };
    case "weather_forecast":
      return {
        now: { temperature: 21.6, code: 2, isDay: 1 }, today: { max: 24, min: 12 },
        hours: [[18, 21, 2, 0], [19, 20, 3, 10], [20, 18, 3, 20], [21, 16, 61, 60], [22, 15, 61, 70], [23, 14, 3, 30]]
          .map(([hour, temperature, code, precipitation]) => ({ time: `2026-10-10T${hour}:00`, temperature, code, precipitation, isDay: hour < 20 ? 1 : 0 })),
        days: [["11", 61, 19, 11, 80], ["12", 2, 23, 10, 10], ["13", 0, 26, 12, 0]]
          .map(([day, code, max, min, precipitation]) => ({ date: `2026-10-${day}`, code, max, min, precipitation })),
      };
    case "export_config":
    case "import_config":
      console.info("[demo]", cmd, args);
      return cmd === "import_config" ? demoConfig : null;
    default:
      return null;
  }
}

export async function invoke(cmd, args = {}) {
  if (isTauri) return T.core.invoke(cmd, args);
  return mockInvoke(cmd, args);
}

async function pickFile(filters) {
  if (isTauri) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    return open({ multiple: false, directory: false, filters });
  }
  const path = window.prompt("Ruta del archivo:", "C:/Windows/notepad.exe");
  return path || null;
}

/** Open a native file picker for choosing an app to pin. */
export function pickAppFile() {
  return pickFile([{ name: "Programas", extensions: ["exe", "lnk", "bat", "cmd"] }]);
}

/** Open a native folder picker for pinning a folder. */
export async function pickFolder() {
  if (isTauri) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    return open({ multiple: false, directory: true });
  }
  const path = window.prompt("Ruta de la carpeta:", "C:/Users");
  return path || null;
}

/** Write a line to the app log file (best-effort, for diagnostics). */
export function logMessage(level, message) {
  try {
    if (isTauri) T.core.invoke("frontend_log", { level, message: String(message) });
    else console[level === "error" ? "error" : "log"]("[booki]", message);
  } catch (_) {
    /* ignore */
  }
}

/** Pick a path to save a file to (for exporting config). */
export async function pickSavePath(defaultName) {
  if (isTauri) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    return save({ defaultPath: defaultName, filters: [{ name: "JSON", extensions: ["json"] }] });
  }
  return window.prompt("Guardar como:", defaultName) || null;
}

/** Pick a JSON file (for importing config). */
export function pickRgbProfile() {
  return pickFile([{ name: "OpenRGB", extensions: ["orp"] }]);
}

export function pickJsonFile() {
  return pickFile([{ name: "JSON", extensions: ["json"] }]);
}

/** Open a native file picker for choosing a custom icon image. */
export function pickImageFile() {
  return pickFile([
    { name: "Imágenes", extensions: ["png", "jpg", "jpeg", "ico", "webp", "gif", "svg", "bmp"] },
  ]);
}

/** Close the current window (used by the settings window). */
export async function closeSelf({ keepAlive = false } = {}) {
  if (isTauri) {
    const current = T.window?.getCurrentWindow?.();
    if (!current) throw new Error("Settings window API unavailable");
    if (keepAlive) await current.hide();
    else await current.destroy();
    return;
  }
  window.close();
}

/** Give this window keyboard focus (a dock flyout opened by a drop from another app). */
export function focusDockWindow() {
  try { T?.window?.getCurrentWindow?.()?.setFocus?.()?.catch?.(() => {}); } catch (_) { /* not in Tauri */ }
}

/** Let Settings finish pending writes before the native close request. */
export async function onCloseRequest(cb) {
  const current = T?.window?.getCurrentWindow?.();
  return current?.onCloseRequested ? current.onCloseRequested(cb) : () => {};
}

// Each WebView has its own origin. Ignore only its actual echoed events;
// a time window would also drop concurrent edits from another Booki window.
const CONFIG_EVENT_ORIGIN = crypto.randomUUID();

/** Broadcast that the config changed so other windows can live-refresh. */
export async function emitConfigChanged() {
  if (T && T.event && T.event.emit) await T.event.emit("booki://config-changed", { origin: CONFIG_EVENT_ORIGIN });
}

/** Listen for config changes from another window. */
export async function onConfigChanged(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://config-changed", (event) => { if (event.payload?.origin !== CONFIG_EVENT_ORIGIN) cb(event.payload); });
}

/** A plan someone had nearly used up has started over: its name. */
export async function onPlanBack(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://ai-plan-back", (event) => cb(event.payload));
}
/** More apps have an update than before: how many now. */
export async function onUpdatesFound(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://updates-found", (event) => cb(event.payload));
}

/** Subscribe to OS file-drop events (dragging items from the desktop). The
    position (physical px, window-relative) lets the dock target a specific tile. */
export async function onFileDrop({ onEnter, onOver, onLeave, onDrop } = {}) {
  if (!(T && T.event && T.event.listen)) return () => {};
  const pos = (e) => (e.payload && e.payload.position) || null;
  const unsubs = await Promise.all([
    T.event.listen("tauri://drag-enter", (e) => onEnter && onEnter(pos(e))),
    T.event.listen("tauri://drag-over", (e) => onOver && onOver(pos(e))),
    T.event.listen("tauri://drag-leave", () => onLeave && onLeave()),
    T.event.listen("tauri://drag-drop", (e) => onDrop && onDrop((e.payload && e.payload.paths) || [], pos(e))),
  ]);
  return () => unsubs.forEach((u) => u());
}

let configSnapshot = null;
const rememberConfig = (value) => { if (value) configSnapshot = structuredClone(value); return value; };
export const config = {
  get: () => invoke("get_config").then(rememberConfig),
  save: (config) => invoke("save_config", { config }).then(rememberConfig),
  patch: (patch, options = {}) => {
    const known = configSnapshot && Object.fromEntries(Object.keys(patch).map((key) => [key, configSnapshot[key]]));
    const base = known || options.base ? { ...known, ...options.base } : undefined;
    return invoke("save_config", { patch, base, expectedRevision: options.expectedRevision ?? configSnapshot?.revision }).then(rememberConfig);
  },
  reset: () => invoke("reset_config").then(rememberConfig),
};

const icons = createAsyncCache((path) => invoke("app_icon", { path }));

export const dock = {
  /** verb "runas" runs the app as administrator (Windows asks first). */
  launch: (path, args = [], verb) => invoke("launch_app", verb ? { path, args, verb } : { path, args }),
  appIcon: (path) => icons.get(path),
  invalidateIcons: () => icons.clear(),
  readNoteDraft: (id) => invoke("read_note_draft", { id }),
  writeNoteDraft: (id, text) => invoke("write_note_draft", { id, text }),
  clearNoteDraft: (id, expected) => invoke("clear_note_draft", { id, expected }),
  quietUpdateSupported: () => invoke("quiet_update_supported"),
  clearUsage: () => invoke("clear_app_usage"),
  /** `{ add: UsedApp[], unused: [pinId, days][], group: pinId[] }` */
  /** Start again with what the notch has learnt about opening. */
  notchForget: () => invoke("notch_forget"),
  dockIdeas: () => invoke("dock_ideas"),
  appIdentities: (paths) => invoke("app_identities", { paths }),
  imageDataUri: (path) => invoke("image_data_uri", { path }),
  setDockFrame: (edge, width, height, hidden = false, homeWidth = null, homeHeight = null) =>
    invoke("set_dock_frame", {
      edge,
      width,
      height,
      hidden,
      homeWidth,
      homeHeight,
    }),
  // Interactive regions of the stage window (window-relative CSS px); `all`
  // keeps the whole window interactive during drags/overlays.
  /** `{ native, out, first }`: whether Rust draws the bar (src-tauri/src/bar/),
   *  bringing it up if it has to, whether it is out, and whether this is the
   *  first page since Booki started. */
  barEngine: () => invoke("bar_engine"),
  /** Whether something of the notch is being used: when not, Rust draws it. */
  notchBusy: (busy) => invoke("notch_busy", { busy }),
  /** `callback()`: the pointer rests on the notch that Rust draws. */
  onNotchOpen: (callback) => (T?.event?.listen ? T.event.listen("booki://notch-open", () => callback()) : Promise.resolve(() => {})),
  /** This page has its listeners: what waits for it can come. */
  pageReady: () => invoke("page_ready"),
  /** Ask the bar to come "out", to "tuck" itself, or say one is "done" with it. */
  barAsk: (what) => invoke("bar_ask", { what }),
  /** `callback(what)`: something the bar wants opened (dock/native-acts.js). */
  onBarAct: (callback) => (T?.event?.listen ? T.event.listen("booki://bar-act", (event) => callback(event.payload || {})) : Promise.resolve(() => {})),
  /** `callback(out)`: the bar came out, or tucked itself away. */
  onBarOut: (callback) => (T?.event?.listen ? T.event.listen("booki://bar-out", (event) => callback(event.payload === true)) : Promise.resolve(() => {})),
  /** What this page knows of the bar and Rust does not yet. */
  barPage: (state) => invoke("bar_page", { state }),
  setHitRects: (rects, all = false) => invoke("set_hit_rects", { rects, all }),
  // Backend cursor watcher: fires when the OS cursor enters/leaves the dock's
  // live regions (DOM events can't see it once the window ignores the mouse).
  onCursorInside: (cb) => {
    if (!(T && T.event && T.event.listen)) return Promise.resolve(() => {});
    return T.event.listen("booki://cursor-inside", (e) => cb(!!e.payload));
  },
  dockCoverWorkarea: () => invoke("dock_cover_workarea"),
  // Explorer-grade thumbnail for a file (photos/videos in folder flyouts).
  fileThumbnail: (path, size) => invoke("file_thumbnail", size ? { path, size } : { path }),
  copyText: (text) => invoke("copy_text", { text }),
  // Recents filtered to one app (by file association) for its context menu.
  recentFilesFor: (path, limit = 6) => invoke("recent_files_for", { appPath: path, limit }),
  // Up to 10 documents from an app's own Jump List "Recent" list
  // ({ name, path }); [] when the app keeps none or on any failure.
  appRecentItems: (path) => invoke("app_recent_items", { path }),
  // Windows toast. Rejects when toasts are off or unavailable, so callers
  // can fall back to the notch toast. Do not disturb is applied by Windows.
  notify: (title, body = "") => invoke("notify", { title, body }),
  // Clipboard history widget: count for the badge, full list for the flyout,
  // copy-back/edit (bumps to front), delete one, clear all.
  clipboardStorageFailed: () => invoke("clipboard_storage_failed"),
  clipboardHistory: (limit = 60) => invoke("clipboard_history", { limit }),
  clipboardCopy: (text) => invoke("clipboard_copy", { text }),
  clipboardDelete: (id) => invoke("clipboard_delete", { id }),
  clipboardFavorite: (id, favorite) => invoke("clipboard_favorite", { id, favorite }),
  clipboardPrivate: (id, value) => invoke("clipboard_private", { id, private: value }),
  clipboardClear: () => invoke("clipboard_clear"),
  clipboardImage: (id) => invoke("clipboard_image", { id }),
  clipboardCopyImage: (id) => invoke("clipboard_copy_image", { id }),
  openWith: (path) => invoke("open_with", { path }),
  // Native OLE drag-out: drag a file from the folder flyout into Explorer or
  // any other app. The OS runs the drag, the target decides copy vs move.
  // Resolves when it ends: "Dropped", "Cancelled", or false if it never began.
  dragOutFiles: async (paths, icon) => {
    if (!isTauri) return false;
    try {
      return await new Promise((resolve, reject) => startDrag({
        item: paths,
        icon:
          icon ||
          "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
      }, ({ result }) => resolve(result)).catch(reject));
    } catch (e) {
      console.warn("drag-out failed", e);
      return false;
    }
  },
  knownFolders: () => invoke("known_folders"),
  syncContextMenu: (enabled, labelPin, labelGroup) =>
    invoke("sync_context_menu", { enabled, labelPin, labelGroup }),
  hideDock: (edge) => invoke("hide_dock", { edge }),
  revealDock: () => invoke("reveal_dock"),
  /** Asked for by name: the dock comes out and stays until it is used. */
  summonDock: () => invoke("notch_reveal"),
  /** Booki's opt-in Claude Code status line and agent hooks:
   *  { statusline, agents: [{ id, available, hooks }] }. */
  agentBridgeStatus: () => invoke("agent_bridge_status"),
  agentStatuslineSet: (on) => invoke("agent_statusline_set", { on }),
  agentHooksSet: (agent, on) => invoke("agent_hooks_set", { agent, on }),
  /** The reveal is painted over the notch: let the notch go. */
  notchHandoff: () => invoke("notch_handoff"),
  notchToast: (title, detail = "") => invoke("notch_toast", { title, detail }),
  notchToastDismiss: () => invoke("notch_toast_dismiss"),
  hideAll: () => invoke("hide_all"),
  clearFullscreenBlackout: () => invoke("clear_fullscreen_blackout"),
  openSettings: () => invoke("open_settings"),
  quit: () => invoke("quit"),
  listWindows: () => invoke("list_windows"),
  /** The desktop of the dock's monitor, as a CSS background; null when unknown. */
  desktopPicture: () => invoke("desktop_picture"),
  /** { adapter, connected, ssid, signal } from `netsh wlan`. */
  /** Nearby networks, strongest first: [{ ssid, signal }]. */
  wifiNetworks: () => invoke("wifi_networks"),
  /** Bluetooth radio: true/false, or null when the PC has none. */
  bluetoothSet: (on) => invoke("bluetooth_set", { on }),
  focusWindow: (hwnd) => invoke("focus_window", { hwnd }),
  toggleWindow: (hwnd) => invoke("toggle_window", { hwnd }),
  closeWindow: (hwnd) => invoke("close_window", { hwnd }),
  openDataDir: () => invoke("open_data_dir"),
  setDockEdge: (edge) => invoke("set_dock_edge", { edge }),
  appVersion: () => invoke("app_version"),
  /** True when Windows started Booki at sign-in. */
  /** What is known of each device's battery; `fresh` asks the devices again. */
  deviceBatteries: (fresh = false) => invoke("device_batteries", { fresh }),
  /** `fresh` reads the plans again instead of the last minute's answer. */
  aiUsage: (fresh = false) => invoke("ai_usage", { fresh }),
  /** `fresh` asks winget again instead of the last list. */
  appUpdates: (fresh = false) => invoke("app_updates", { fresh }),
  /** Booki's own copies of plugins with a newer pinned version. */
  pluginsOutdated: () => invoke("plugins_outdated"),
  appUpdate: (id = null) => invoke("app_update", { id }),
  rgbProfiles: () => invoke("rgb_profiles"),
  rgbApply: (profile = null) => invoke("rgb_apply", { profile }),
  masterVolumeSet: (percent, muted) => invoke("volume_set_state", { percent, muted }),
  appVolumes: () => invoke("app_volumes"),
  appVolumeSet: (id, percent, muted) => invoke("app_volume_set", { id, percent, muted }),
  pluginOpen: (id, profile = null) => invoke("plugin_open", { id, profile }),
  pluginDownload: (url, directory = null, format = "video", jobId = null, quality = "best") => invoke("plugin_download", { url, directory, format, jobId, quality }),
  pluginCancelDownload: (id) => invoke("plugin_cancel_download", { id }),
  pluginStatus: (id) => invoke("plugin_status", { id }),
  pluginInstall: (id) => invoke("plugin_install", { id }),
  pluginUninstall: (id) => invoke("plugin_uninstall", { id }),
  launchedAtLogin: () => invoke("launched_at_login").then(Boolean).catch(() => false),
  openLocation: (path) => invoke("open_location", { path }),
  /** The changing readings on the screen now: "stats", "wifi", "bluetooth". */
  followReadings: (kinds) => invoke("follow_readings", { kinds }),
  searchFiles: (query) => invoke("search_files", { query }),
  /** "lock", "sleep", "dnd-on" or "dnd-off". */
  quickAction: (action) => invoke("quick_action", { action }),
  applyHotkeys: (toggle, positions, modifier, launcher) =>
    invoke("apply_hotkeys", { toggle, positions, modifier, launcher }),
  /** "ok", "invalid", "booki" (one of Booki's own) or "taken" (another app's). */
  /** Shortcuts that do nothing because another program has them. */
  hotkeysRefused: () => invoke("hotkeys_refused").then((list) => (Array.isArray(list) ? list : [])),
  hotkeyCheck: (accelerator, pin) => invoke("hotkey_check", { accelerator, pin }),
  movePaths: (paths, dest) => invoke("move_paths", { paths, dest }),
  listMonitors: () => invoke("list_monitors"),
  monitorAtCursor: () => invoke("dock_monitor_at_cursor"),
  appUsage: () => invoke("app_usage"),
  fetchFavicon: (url) => invoke("fetch_favicon", { url }),
  openChangelog: () => invoke("open_changelog"),
  takePendingChangelog: () => invoke("take_pending_changelog"),
  openSettingsTab: (tab) => invoke("open_settings_tab", { tab }),
  openWidgetSettings: (id) => invoke("open_settings_tab", { tab: `widget:${encodeURIComponent(id)}` }),
  captureSessionActive: () => invoke("capture_session_active"),
  takePendingTab: () => invoke("take_pending_tab"),
  trashPaths: (paths) => invoke("trash_paths", { paths }),
  emptyTrash: () => invoke("empty_trash"),
  appNoticesAccess: (ask = false) => invoke("app_notices_access", { ask }),
  appNoticeSources: () => invoke("app_notice_sources"),
  appNoticeDone: (id) => invoke("app_notice_done", { id }),
  mediaToggle: () => invoke("media_toggle"),
  mediaNext: () => invoke("media_next"),
  mediaPrev: () => invoke("media_prev"),
  notchPreview: () => invoke("notch_preview"),
  volumeSet: (pct) => invoke("volume_set", { pct }),
  profileList: () => invoke("profile_list"),
  profileSave: (name, overwrite = false) => invoke("profile_save", { name, overwrite }),
  profileApply: (name, expected) => invoke("profile_apply", { name, expected }),
  profilePreview: (name) => invoke("profile_preview", { name }),
  profileDuplicate: (name, newName) => invoke("profile_duplicate", { name, newName }),
  profileRename: (name, newName) => invoke("profile_rename", { name, newName }),
  profileDeleted: () => invoke("profile_deleted"),
  profileRestore: (token) => invoke("profile_restore", { token }),
  profileDelete: (name) => invoke("profile_delete", { name }),
  exportDiagnostics: (path) => invoke("export_diagnostics", { path }),
  weatherSearch: (city) => invoke("weather_search", { city }),
  weatherCurrent: (latitude, longitude) => invoke("weather_current", { latitude, longitude }),
  weatherForecast: (latitude, longitude) => invoke("weather_forecast", { latitude, longitude }),
  exportConfig: (path) => invoke("export_config", { path }),
  backupFile: (folder) => invoke("backup_file", { folder }),
  importConfig: (path, expected) => invoke("import_config", { path, expected }),
  previewImport: (path) => invoke("preview_config_import", { path }),
  pathsExist: (paths) => invoke("paths_exist", { paths }),
  setAutostart: (enabled) => invoke("set_autostart", { enabled }),
  getAutostart: () => invoke("get_autostart"),
  /** `{ folders, files, pictures }` */
  folderSummary: (path) => invoke("folder_summary", { path }),
  listDir: (path, offset = 0, limit = 80, query = "", order = "name") => invoke("list_dir", { path, offset, limit, query, order }),
  relocateShortcut: (id, toDesktop) => invoke("relocate_shortcut", { id, toDesktop }),
  isDir: (path) => invoke("is_dir", { path }),
  listInstalledApps: (refresh = false) => invoke("list_installed_apps", { refresh }),
  onSystemChange: (kind, callback) => {
    if (!(T && T.event && T.event.listen)) return Promise.resolve(() => {});
    return T.event.listen(`booki://${kind}-changed`, callback);
  },
  /** Every app that can go on the dock, once each (app_shelf.rs). */
  appShelf: (refresh = false) => invoke("app_shelf", { refresh }),
  frequentApps: (limit = 12) => invoke("frequent_apps", { limit }),
  /** Tell the backend which language the pages resolved, for the tray menu and the Settings title. */
  syncNativeLanguage: (language) => invoke("sync_native_language", { language }),
  /** { desktop, occluded, fullscreen } as last settled; the events only carry changes. */
  sceneSnapshot: () => invoke("scene_snapshot"),
  /** { displayOn, energySaver } as Windows last reported them. */
  displayOn: () => invoke("display_on"),
  /** Window handles flashing for attention on the taskbar. */
  attentionWindows: () => invoke("attention_windows"),
  dismissAttention: (hwnds) => invoke("dismiss_attention", { hwnds }),
};

/** Listen for "switch to a pending settings tab" (settings re-asks the backend). */
export async function onShowTab(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://show-tab", () => cb());
}

/** Listen for a position hotkey (modifier+1…9): launch the Nth dock item. */
export async function onLaunchIndex(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://launch-index", (e) => cb(e.payload));
}

/** The shortcut of one pin was pressed: open it, wherever it is. */
export async function onActivatePin(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://activate-pin", (e) => cb(String(e.payload || "")));
}

/** Listen for "cursor pushed against the dock's edge" (reveal a hidden dock). */
export async function onHotEdge(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://hot-edge", () => cb());
}

/** What is on the screen around the dock, whole, whenever it changes:
 *  `{ desktop, occluded, fullscreen, away }` (watch/screen.rs). */
export async function onScene(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://scene", (e) => cb(e.payload || {}));
}

/** The notch hands its files to the dock, which sends them with Blip. */
export async function emitSendFiles(paths) {
  if (T && T.event && T.event.emit) await T.event.emit("booki://send-files", { paths });
}
export async function onSendFiles(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://send-files", (event) => cb(event.payload?.paths || []));
}

/** Right-click on the notch: it brings the dock back and asks it to open
 * its own menu there, so both share one menu. */
export async function emitNotchMenu() {
  if (T && T.event && T.event.emit) await T.event.emit("booki://notch-menu", null);
}

/** The dock opens its menu where the notch was right-clicked. */
export async function onNotchMenu(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://notch-menu", () => cb());
}

/** The dock followed the pointer to another display. */
export async function onDockMonitorChanged(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://dock-monitor-changed", () => cb());
}

/** Listen for the "reveal the dock" signal (fired when the notch is clicked). */
export async function onReveal(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://reveal", () => cb());
}

/** Notch hover / non-focus reveal — show the dock without pinning it open. */
export async function onSoftReveal(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://soft-reveal", () => cb());
}

export async function onCaptureSession(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://capture-session", (e) => cb(!!e.payload));
}

/** Listen for the "show what's new" signal (settings shows the changelog modal). */
export async function onShowChangelog(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://show-changelog", () => cb());
}

/** Listen for the quick launcher shortcut. */
export async function onLauncher(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://launcher", () => cb());
}

/** Listen for tray / hotkey show-hide toggle. */
export async function onToggleDock(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://toggle-dock", () => cb());
}

/** What the foreground app takes of the notch's monitor: "free", "maximized" or "fullscreen". */
export async function onScreen(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://screen", (e) => cb(e.payload || "free"));
}

/** The pointer came near the notch (or left), even while it is out of sight. */
export async function onNotchNear(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://notch-near", (e) => cb(!!e.payload));
}

/** Listen for a toast message to render on the notch window. */
export async function onNotchToast(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://notch-toast", (e) => {
    const p = e.payload;
    if (p && typeof p === "object") cb(p);
    else cb({ title: String(p || ""), detail: "" });
  });
}

/** Another app's notification, chosen in Settings: { id, appId, app, title, body, more }. */
export async function onAppNotice(cb) {
  if (!T?.event?.listen) return () => {};
  return T.event.listen("booki://app-notice", (event) => { if (event.payload && typeof event.payload === "object") cb(event.payload); });
}

/** A task's time has come: { widget, task, text, at }. */
export async function onReminder(cb) {
  if (!T?.event?.listen) return () => {};
  const off = await T.event.listen("booki://reminder", (event) => { if (event.payload?.task) cb(event.payload); });
  // One that is already late waits until somebody can show it.
  await invoke("reminders_ready").catch(() => {});
  return off;
}

/** A notice action resolves only against callbacks already registered by dock. */
export async function onNoticeAction(cb) {
  if (!T?.event?.listen) return () => {};
  return T.event.listen("booki://notice-action", (event) => cb(event.payload));
}
export async function emitNoticeAction(id, index) {
  if (!T?.event?.emit) return;
  return T.event.emit("booki://notice-action", { id, index });
}

/** Claude Code / Codex changed state: { provider, state, since }. */
export async function onAgentActivity(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://agent-activity", (e) => { if (e.payload && typeof e.payload === "object") cb(e.payload); });
}

/** Fade the notch toast out before blackout. */
export async function onNotchToastOut(cb) {
  if (!(T && T.event && T.event.listen)) return () => {};
  return T.event.listen("booki://notch-toast-out", () => cb());
}


/** Progress of a yt-dlp download: { state, percent, title, path }. */
export async function onDownloadEvent(callback) {
  if (!(T?.event?.listen)) return () => {};
  return T.event.listen("plugin-download", (event) => callback(event.payload));
}

export async function onLinkDrop(callback) {
  if (!(T?.event?.listen)) return () => {};
  return T.event.listen("booki://link-drop", (event) => callback(event.payload));
}
