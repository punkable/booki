/* The simpler cards: the PC's load, updates, lighting, clipboard, Wi-Fi,
   Bluetooth and Windows' settings. */
import { note } from "../../activity.js";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { singleFlight } from "../async-cache.js";
import { widgetLabel } from "../helpers.js";
import { notify } from "../notices.js";
import { remember } from "../trace.js";
import { shownUpdates, TONE_COLORS, updatesReading } from "../readings.js";
import { S } from "../state.js";
import { setTileLabel } from "../tooltip.js";
import { dockPreviewSnippet, setPreviewSubText, setSystem, setText } from "../widget-view.js";
import { eachWidget, setWidgetAvailable } from "./registry.js";

/** The load of the PC, as Rust sends it while it is on the screen. */
export function paintStats(stats) {
  remember(stats);
  if (!stats || S.hiddenState) return;
  const labels = { cpu: "CPU", ram: "RAM", disk: t("w.disk"), net: t("w.net") };
  eachWidget("system", (el) => setSystem(el, stats, labels));
}

// Updates (winget): how many apps have an update; asked every six hours.
// A rise in the count is announced once.
let lastUpdateCount = -1;
export const pollUpdates = singleFlight(async () => {
  let list = null;
  try { list = shownUpdates((await updatesReading.fresh(6 * 3600000)) || [], S.cfg?.ignoredUpdates); } catch (_) { list = null; }
  eachWidget("updates", (el) => {
    setWidgetAvailable(el, list !== null);
    if (list === null) { setText(el, t("w.updates"), "—"); setTileLabel(el, t("perr.appInstaller")); return; }
    setText(el, list.length ? t("up.some").replace("{n}", () => list.length) : t("up.none"), String(list.length));
    setTileLabel(el, list.length ? list.slice(0, 12).map((u) => `${u.name} · ${u.current} → ${u.available}`).join("\n") : t("up.none"));
    el.dataset.tone = list.length ? "fair" : "good";
    if (el.dataset.autoAccent) el.style.setProperty("--w-accent", TONE_COLORS[list.length ? "fair" : "good"]);
  });
  if (list && list.length > lastUpdateCount && lastUpdateCount >= 0) {
    const n = String(list.length);
    void note("updates", [], { detail: n });
    notify(t("up.found").replace("{n}", () => n), "", { kind: "updates", glyph: "refresh" });
  }
  if (list) lastUpdateCount = list.length;
});

// Lighting (OpenRGB): the card names the profile last applied from Booki.
export function paintLighting() {
  let current = "";
  try { current = localStorage.getItem("booki.rgbProfile") || ""; } catch (_) { current = ""; }
  if (current === "\u0000off") current = t("rgb.off");
  eachWidget("lighting", (el) => {
    setText(el, t("w.lighting"), current || "—");
    setTileLabel(el, current ? `${t("w.lighting")} · ${current}` : t("widget.lightingDesc"));
  });
}

// Clipboard-history widget: the bar card shows a live PREVIEW of the most
// recent copy (not just a bare count) — reads at a glance, like a real
// notification card. The full list is fetched once, when the flyout opens.
function renderClipboardSummary({ count, preview, image }, picture) {
  eachWidget("clipboard", (el) => {
    const shown = image ? t("clip.image") : preview ? dockPreviewSnippet(preview) : t("clip.empty");
    setPreviewSubText(el, shown, !preview && !image);
    // A copied picture is its own icon.
    const face = el.querySelector(".w-pv-ico");
    face?.classList.toggle("has-picture", !!picture);
    if (face) face.style.backgroundImage = picture ? `url("${picture}")` : "";
    const badge = el.querySelector(".w-pv-count");
    if (badge) badge.textContent = count > 0 ? (count > 99 ? "99+" : String(count)) : "";
    setTileLabel(el, widgetLabel("clipboard"));
  });
}
let lastPicture = { id: undefined, src: null };
export async function paintClipboard(now) {
  if (!now) return;
  if (now.image !== lastPicture.id) lastPicture = { id: now.image, src: now.image ? await dockApi.clipboardImage(now.image).catch(() => null) : null };
  renderClipboardSummary(now, lastPicture.src);
}

export function paintWifi(wifi) {
  eachWidget("wifi", (el) => {
    const value = !wifi?.adapter ? t("conn.noAdapter") : wifi.connected ? wifi.ssid || t("conn.on") : t("conn.offline");
    setText(el, t("w.wifi"), value);
    el.classList.toggle("off", !wifi?.connected);
    setTileLabel(el, wifi?.connected && wifi.ssid ? `${t("w.wifi")} · ${wifi.ssid} · ${wifi.signal}%` : `${t("w.wifi")} · ${value}`);
  });
}

export function paintBluetooth(on) {
  eachWidget("bluetooth", (el) => {
    const value = on == null ? t("conn.noAdapter") : on ? t("conn.on") : t("conn.off");
    setText(el, t("w.bluetooth"), value);
    el.classList.toggle("off", on !== true);
    setTileLabel(el, `${t("w.bluetooth")} · ${value}`);
  });
}

export function paintSettingsWidget() {
  eachWidget("winsettings", (el) => { setText(el, t("w.winsettings"), t("conn.open")); setTileLabel(el, t("widget.winsettingsDesc")); });
}
