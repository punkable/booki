/* When the live cards are painted and asked for, while the dock is visible.
   Most readings are announced by Rust (live-state.js); each card's painting is
   in cards/. */
import { batteryState, bluetoothState, clipboardState, mediaState, statsState, volumeState, wifiState } from "../live-state.js";
import { STAT_WIDGETS } from "../widgets-meta.js";
import { pollAi } from "./cards/ai.js";
import { paintBattery, pollDevices } from "./cards/devices.js";
import { paintMedia, paintVolume } from "./cards/media.js";
import { anyPinnedWidget, widgetPresent } from "./cards/registry.js";
import { stopRotation, syncRotation } from "./cards/rotation.js";
import { paintBluetooth, paintClipboard, paintLighting, paintSettingsWidget, paintStats, paintWifi, pollUpdates } from "./cards/small.js";
import { tickClocks } from "./cards/time.js";
import { paintDownloads } from "./collector.js";
import { interest } from "./interest.js";
import { updatesReading } from "./readings.js";
import { S } from "./state.js";

// Calls into modules that import this one. dock.js wires them before boot, so
// the imports never form a cycle.
const deps = {};
export function wireLiveWidgets(fns) { Object.assign(deps, fns); }

let widgetPollTimer = null;
let pollDue = {};
// What startPolls last scheduled for, so a re-render that keeps the same live
// widgets can repaint without throwing away every timer and its cadence.
let pollKey = "";
let pollsActive = false;

export function stopPolls() {
  clearInterval(widgetPollTimer);
  widgetPollTimer = null;
  stopRotation();
  showsOnBar.release();
  // Also stop the running-app/trash poll so a tucked-away dock burns zero timer
  // wakeups (not just early-returns). Resumed by startPolls on reveal.
  clearInterval(S.pollTimer);
  S.pollTimer = null;
  pollsActive = false;
}
// Display power and Energy Saver, as Windows reports them. With the display
// off nothing on screen can change for anyone, so every poll stops; turning
// it back on restarts them through startPolls, which still honours a
// tucked-away dock. Energy Saver doubles the cadence of everything but the
// clock, which has to tick on time.
let energySaver = false;
export function pollSlowdown() { return energySaver ? 2 : 1; }
export function onDisplayPower(on) {
  if (S.displayOff === !on) return;
  S.displayOff = !on;
  if (S.displayOff) stopPolls();
  else startPolls();
}
export function onEnergySaver(on) {
  if (energySaver === !!on) return;
  energySaver = !!on;
  if (pollsActive) startPolls(); // pick up the new cadence
}
function pollKinds() {
  return {
    clock: widgetPresent(["clock", "focus"]),
    local: widgetPresent(["calendar", "weather"]),
    stats: widgetPresent(STAT_WIDGETS),
    battery: widgetPresent("battery"),
    media: widgetPresent("media"),
    volume: widgetPresent("volume") || anyPinnedWidget((item) => item.widget === "media" && !!item.style?.scrollVolume),
    clipboard: widgetPresent("clipboard"),
    devices: widgetPresent("devices"),
    ai: widgetPresent("ai"),
    collector: widgetPresent("collector"),
    updates: widgetPresent("updates"),
    lighting: widgetPresent("lighting"),
    wifi: widgetPresent("wifi"),
    bluetooth: widgetPresent("bluetooth"),
    winsettings: widgetPresent("winsettings"),
  };
}
// What Rust announces needs no timer: the first card that shows a reading
// starts following it, later ones are painted with what is known.
const showsOnBar = interest();
const followed = new Set();
function follow(state, paint) {
  if (followed.has(state)) { if (state.value !== undefined) paint(state.value); return; }
  followed.add(state);
  state.subscribe(paint);
}
// First paint so freshly built cards aren't blank until the next tick.
function paintPolls(k) {
  if (k.clock || k.local) tickClocks();
  if (k.stats) follow(statsState, paintStats);
  if (k.media) follow(mediaState, paintMedia);
  if (k.volume) follow(volumeState, paintVolume);
  if (k.battery) follow(batteryState, paintBattery);
  if (k.clipboard) follow(clipboardState, paintClipboard);
  if (k.devices) pollDevices();
  if (k.ai) pollAi();
  if (!k.devices && !k.ai) syncRotation();
  if (k.collector) paintDownloads();
  if (k.updates) pollUpdates();
  if (k.lighting) paintLighting();
  if (k.wifi) follow(wifiState, paintWifi);
  if (k.bluetooth) follow(bluetoothState, paintBluetooth);
  if (k.winsettings) paintSettingsWidget();
}
/* Called after the bar or a flyout was rebuilt. Restarts the timers only when
   the set of live widget kinds changed; otherwise it just repaints the new
   cards (and running-app dots) and keeps every poll's cadence. */
export function syncPolls({ repaint = true } = {}) {
  if (S.hiddenState || S.displayOff) return;
  const kinds = pollKinds();
  if (!pollsActive || JSON.stringify(kinds) !== pollKey) { startPolls(); return; }
  if (!repaint) return;
  S.appPollTick?.(); // running dots and the trash badge on the new tiles
  paintPolls(kinds);
}
export function startPolls() {
  clearInterval(widgetPollTimer);
  widgetPollTimer = null;
  if (S.cfg?.notchAgents !== false && !S.displayOff) pollAi();
  if (S.hiddenState || S.displayOff) return; // tucked away or screen off → stay idle
  deps.startRunningPoll(); // running-app indicators + trash badge (independent of widgets)
  const k = pollKinds();
  // Rust reads these only while they are on the screen.
  showsOnBar.want([k.stats && "stats", k.wifi && "wifi", k.bluetooth && "bluetooth"]);
  pollKey = JSON.stringify(k);
  pollsActive = true;
  paintPolls(k);
  // Only what nobody announces is asked for: the clock, and three slow ones.
  // With none of them on the screen there is no timer at all.
  if (!k.clock && !k.local && !k.devices && !k.ai && !k.updates) return;
  const slow = pollSlowdown();
  const every = {
    // Device batteries change slowly and the query walks Windows' device list.
    devices: [k.devices, 15000 * slow, pollDevices],
    ai: [k.ai, 300000 * slow, pollAi],
    // Updates reuse their reading until it is six hours old.
    updates: [k.updates, 600000, pollUpdates],
  };
  // They all ran just now, so each is due a whole interval from here.
  const start = Date.now();
  pollDue = Object.fromEntries(Object.entries(every).map(([name, [, interval]]) => [name, start + interval]));
  widgetPollTimer = setInterval(() => {
    if (S.hiddenState || S.displayOff) return;
    const now = Date.now();
    if (k.clock || k.local) tickClocks();
    for (const [name, [wanted, interval, poll]] of Object.entries(every)) {
      if (wanted && now >= pollDue[name]) { pollDue[name] = now + interval; poll(); }
    }
  }, k.clock ? 1000 : k.devices || k.ai ? 15000 : 60000);
}

/** After updating apps from the panel, read the list again. */
export function refreshUpdates() { updatesReading.refreshAfter().catch(() => {}).finally(() => pollUpdates()); }
