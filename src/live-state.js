/* What is playing, the volume, the battery and Do not disturb, as Rust
   publishes them (src-tauri/src/readings.rs). Rust does the watching and sends
   an event with the new value; a page only asks once, when it starts, and
   after something it changed itself. */
import { dock, invoke } from "./api.js";

function reading(kind, read, decode = (payload) => payload) {
  const subscribers = new Set();
  let value;
  let known = false;
  let started = false;
  let turn = 0; // a slow read must not replace what an event brought meanwhile
  const publish = (next) => {
    value = next;
    known = true;
    for (const fn of [...subscribers]) fn(next);
  };
  const settle = async (source) => {
    const mine = ++turn;
    const next = await source;
    if (mine === turn) publish(next);
    return value;
  };
  const refresh = () => settle(read());
  const start = () => {
    if (started) return;
    started = true;
    dock.onSystemChange(kind, (event) => {
      // Without a value the event only says "look again".
      settle(event?.payload == null ? read() : decode(event.payload)).catch(() => {});
    }).catch(() => {});
    refresh().catch(() => {});
  };
  return {
    get value() { return value; },
    /** Ask now; rejects when the reading fails and keeps the last value. */
    refresh,
    /** Take the answer to a question of your own as the new value. */
    settle,
    /** Hear of new values without asking for them. */
    watch(fn) { subscribers.add(fn); },
    /** Call `fn` with the current value, if there is one, and with every new one. */
    subscribe(fn) {
      subscribers.add(fn);
      if (known) fn(value);
      start();
      return () => subscribers.delete(fn);
    },
    /** Ask again for `fn`, which from the first time on hears every change. */
    ask(fn) {
      if (subscribers.has(fn)) refresh().catch(() => {});
      else this.subscribe(fn);
    },
  };
}

// Covers are large, so an event only names the current one.
let art = { id: "", src: null };
const stamp = (media) => (media ? { ...media, fetchedAt: Date.now() } : null);
async function withArt(media) {
  if (!media) return null;
  const at = Date.now();
  if (media.art_id && media.art_id !== art.id) {
    const src = await invoke("media_art", { id: media.art_id }).catch(() => null);
    if (src) art = { id: media.art_id, src };
  }
  return { ...media, thumb: media.art_id && media.art_id === art.id ? art.src : null, fetchedAt: at };
}

/** `{ title, artist, playing, thumb, position_ms, duration_ms, can_seek, source, fetchedAt }` or null. */
export const mediaState = reading("media", async () => {
  const media = stamp(await invoke("media_info"));
  if (media?.art_id && media.thumb) art = { id: media.art_id, src: media.thumb };
  return media;
}, (payload) => withArt(payload.media ?? null));

/** `{ level, muted }`, or null when Windows cannot say. */
const volume = (pair) => (Array.isArray(pair) ? { level: Number(pair[0]), muted: !!pair[1] } : null);
export const volumeState = reading("volume", async () => volume(await invoke("volume_info")), volume);

/** `{ level, charging }`, or null on a PC without a battery. */
const battery = (pair) => (Array.isArray(pair) && pair[0] >= 0 ? { level: Number(pair[0]), charging: !!pair[1] } : null);
export const batteryState = reading("battery", async () => battery(await invoke("battery_status")), battery);

/** true, false, or null while Windows' Do not disturb cannot be read. */
export const dndState = reading("dnd", async () => {
  const on = await invoke("dnd_state");
  return typeof on === "boolean" ? on : null;
});

/** The PC's load: `{ cpu, mem, disk, net_down_kbps, net_up_kbps, … }`. Sent only
 *  while the dock says it is on the screen (dock/interest.js), like the next two. */
export const statsState = reading("stats", () => invoke("system_stats"));

/** `{ adapter, connected, ssid, signal }`. */
export const wifiState = reading("wifi", () => invoke("wifi_status"));

/** Whether the Bluetooth radio is on; null on a PC without one. */
export const bluetoothState = reading("bluetooth", () => invoke("bluetooth_state"), (payload) => payload?.on ?? null);

/** `[{ name, level, kind, charging, source }]`, lowest first: what Rust knows of
 *  each device (device_battery.rs). A mouse that sleeps keeps its last level. */
export const devicesState = reading("devices", async () => (await invoke("device_batteries")) || []);

/** `{ count, preview, image }`: what was copied last. */
export const clipboardState = reading("clip-history", () => invoke("clipboard_summary"));

/** What is in front on the notch's monitor: "video", "game", "creative", "code" or "desk". */
export const placeState = reading("place", async () => String(await invoke("foreground_place") || "desk"));

/** `{ microphone: [names], camera: [names] }`: the apps using them right now. */
export const captureState = reading("capture-use", () => invoke("capture_use"));

/** Files left on the notch: `[{ path, name, folder }]`, newest first. */
export const trayState = reading("tray", async () => (await invoke("tray_files")) || []);

/** What is spent of each AI plan (ai_usage.rs), followed while its widget is on
 *  the dock. */
export const aiState = reading("ai-usage", async () => (await invoke("ai_usage")) || []);

/** Apps with an update, or null when winget is not on this PC. */
export const appUpdatesState = reading("app-updates", () => invoke("app_updates").catch(() => null), (payload) => payload.list ?? null);

/** The open windows, and pin id → the handles of its own (running.rs). */
export const openState = reading("windows", () => invoke("open_apps"));
/** How many things are in the bin, followed while it is on the dock. */
export const trashState = reading("trash", () => invoke("trash_count"));

/** `{ program, name, path, after? }`: the app that usually comes next, or null. */
export const suggestionState = reading("suggestion", () => invoke("suggestion"));

/** `[{ id, at, kind, names, detail, pins, undone }]`, newest first. */
export const activityState = reading("activity", async () => (await invoke("activity_list")) || []);

/** Where the song is now: the last reading plus the time since. Null without a timeline. */
export function mediaPosition(media, now = Date.now()) {
  if (!Number(media?.duration_ms) || media.position_ms == null) return null;
  const position = Number(media.position_ms) + (media.playing ? now - (media.fetchedAt || now) : 0);
  return Math.max(0, Math.min(Number(media.duration_ms), position));
}
