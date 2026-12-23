/* Batteries: the PC's, and those of headsets, mice and keyboards. */
import { t } from "../../i18n.js";
import { findWidgetPin } from "../helpers.js";
import { notify } from "../notices.js";
import { batteryTone, deviceReading, matchDevice, shortDeviceName, TONE_COLORS } from "../readings.js";
import { S } from "../state.js";
import { setTileLabel } from "../tooltip.js";
import { setMetric, setText } from "../widget-view.js";
import { eachWidget, resetGlyph, setCornerGlyph, setWidgetAvailable, widgetPresent } from "./registry.js";
import { syncRotation } from "./rotation.js";

export function paintBattery(battery) {
  if (S.hiddenState) return;
  eachWidget("battery", (el) => {
    setWidgetAvailable(el, !!battery);
    if (!battery) { setText(el, t("w.battery"), "—"); return; }
    setMetric(el, t("w.battery"), battery.level);
    el.classList.toggle("charging", battery.charging);
    // A ring left at its default color (never manually re-colored) follows
    // the charge: green, amber, red, and pulses near empty while unplugged.
    // A color the user picked on purpose is kept; the pulse still applies.
    const tone = batteryTone(battery.level, battery.charging);
    el.dataset.tone = tone;
    el.classList.toggle("needs-attention", !battery.charging && battery.level <= 10);
    if (el.dataset.autoAccent) el.style.setProperty("--w-accent", TONE_COLORS[tone]);
  });
}

// Headsets, earbuds, mice and keyboards that report a battery to Windows.
// The card takes each device in turn (about every 6 s, lowest first) with an
// icon for its kind; its hint lists them all.
const KIND_ICON = { headset: "headphones", mouse: "mouse", keyboard: "device-keyboard", gamepad: "gamepad" };
let deviceTurn = 0;
export const canTurnDevices = () => widgetPresent("devices") && (deviceReading.last || []).length > 1;
export function turnDevices() { deviceTurn++; paintDevices(deviceReading.last); }
function paintDevices(list) {
  // Nothing is known yet: the card waits as it is, it does not say "none".
  if (!Array.isArray(list)) return;
  eachWidget("devices", (el) => {
    // A card made for one device follows only that one, under its short name.
    const style = findWidgetPin(el.dataset.id)?.style;
    const own = style?.device;
    // Rust keeps a device that only sleeps, so one that is missing here did
    // go away; its old percentage would say that it still reports.
    const found = own ? matchDevice(list, own, style.deviceKind) : null;
    const mine = own ? [found].filter(Boolean) : list;
    setWidgetAvailable(el, mine.length > 0);
    if (!mine.length) {
      resetGlyph(el, "devices");
      el.classList.remove("charging", "needs-attention");
      el.dataset.tone = "unknown";
      if (el.dataset.autoAccent) el.style.setProperty("--w-accent", "var(--ink-2)");
      setText(el, own ? shortDeviceName(own) : t("w.devices"), "?");
      setTileLabel(el, own ? `${own} · ${t("dev.disconnected")}` : t("w.devicesNone"));
      return;
    }
    const shown = own ? mine[0] : mine[(style?.rotate === false ? 0 : deviceTurn) % mine.length];
    // Charging shows the bolt in the ring and says so under the name.
    if (shown.charging) setCornerGlyph(el, "zap", "device-charging");
    else setCornerGlyph(el, KIND_ICON[shown.kind] || "battery", `device-${shown.kind || "other"}`);
    el.classList.toggle("charging", !!shown.charging);
    const label = own ? shortDeviceName(shown.name) : shown.name;
    setMetric(el, shown.charging ? `${label} · ${t("dev.charging")}` : label, shown.level);
    setTileLabel(el, mine.map((d) => `${d.name} · ${d.level}%${d.charging ? ` · ${t("dev.charging")}` : ""}`).join("\n"));
    // The ring speaks the battery: green, amber, red; it pulses when a device
    // is about to die (any of them, not only the one on screen).
    const tone = batteryTone(shown.level, shown.charging);
    el.dataset.tone = tone;
    el.classList.toggle("needs-attention", mine.some((d) => !d.charging && d.level <= 10 && d.settled !== false));
    if (el.dataset.autoAccent) el.style.setProperty("--w-accent", TONE_COLORS[tone]);
  });
}
/** Every reading Rust sends, and again after the cards are drawn. */
export function showDevices(list) {
  if (!Array.isArray(list)) return;
  paintDevices(list); syncRotation(); warnLowDevices(list); announceDeviceChanges(list);
}

// "Headphones connected · 100%" / "Headphones disconnected", like a phone.
// The first reading only sets the baseline; nothing is announced at start.
let knownDevices = null;
function announceDeviceChanges(list) {
  // AirPods are heard when they are near, whatever they are connected to.
  const now = new Map(list.filter((d) => d.source !== "airpods").map((d) => [d.name, d]));
  if (knownDevices) {
    for (const [name, d] of now) if (!knownDevices.has(name)) notify(t("dev.connectedNotice").replace("{name}", () => shortDeviceName(name, 40)), Number.isFinite(d.level) ? `${d.level}%` : "", { kind: "devices", glyph: KIND_ICON[d.kind] || "battery" });
    for (const [name, d] of knownDevices) if (!now.has(name)) notify(t("dev.disconnectedNotice").replace("{name}", () => shortDeviceName(name, 40)), "", { kind: "devices", glyph: KIND_ICON[d.kind] || "battery" });
  }
  knownDevices = now;
}

// One notice per device when it crosses 10%, not again until it recovers.
const warnedDevices = new Set();
function warnLowDevices(list) {
  for (const d of list) {
    if (d.settled === false) continue; // one stray reading is no alarm
    if (!d.charging && d.level <= 10) {
      if (!warnedDevices.has(d.name)) { warnedDevices.add(d.name); notify(t("dev.low"), `${d.name} · ${d.level}%`, { critical: true, glyph: KIND_ICON[d.kind] || "battery" }); }
    } else if (d.charging || d.level > 15) warnedDevices.delete(d.name);
  }
}
