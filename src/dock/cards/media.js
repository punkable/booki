/* What is playing, and the volume. */
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { volumeState } from "../../live-state.js";
import { mediaSourcePin, ownsMedia } from "../app-widgets.js";
import { findWidgetPin } from "../helpers.js";
import { S } from "../state.js";
import { setTileLabel } from "../tooltip.js";
import { MEDIA_SVG, setMediaText, setMetric, setText, volumeStep } from "../widget-view.js";
import { eachWidget, setWidgetAvailable } from "./registry.js";

// Now-playing card: the system media session (Spotify, browser, …).
// The play/pause glyph is only rebuilt when the state flips, not every poll.
function setMediaToggle(toggle, playing) {
  if (!toggle || toggle.dataset.playing === String(playing)) return;
  toggle.dataset.playing = String(playing);
  toggle.innerHTML = playing ? MEDIA_SVG.pause : MEDIA_SVG.play;
}
export function paintMedia(now) {
  if (S.hiddenState) return;
  eachWidget("media", (el) => {
    // Inside an app widget, only that app's own session shows.
    const m = el.dataset.appId ? (ownsMedia(findWidgetPin(el.dataset.appId) || {}, now?.source) ? now : null) : now;
    if (el.dataset.appId) el.classList.toggle("aw-idle", !m);
    const art = el.querySelector(".w-art");
    const ico = el.querySelector(".w-ico");
    const toggle = el.querySelector(".w-ctl-toggle");
    setWidgetAvailable(el, !!m);
    if (!m) {
      setText(el, t("w.media"), t("w.mediaIdle"), t("w.media"));
      delete el.dataset.mqTitle;
      el.classList.remove("playing");
      if (art) { art.style.display = "none"; art.removeAttribute("data-src"); }
      if (ico) ico.style.display = "";
      setMediaToggle(toggle, false);
      return;
    }
    // The standalone widget takes the identity of the app that is playing.
    const owner = el.dataset.appId ? null : mediaSourcePin(m.source, S.cfg?.pinned || []);
    setMediaText(el, m.artist || owner?.name || t("w.media"), m.title || "—");
    setTileLabel(el, [m.title, m.artist, owner?.name].filter(Boolean).join(" — ") || t("w.media"));
    el.classList.toggle("playing", !!m.playing);
    setMediaToggle(toggle, !!m.playing);
    if (art && m.thumb) {
      // Cross-fade the album art when the track's art actually changes.
      if (art.dataset.src !== m.thumb) {
        art.dataset.src = m.thumb;
        art.style.opacity = "0";
        art.onload = () => { art.style.opacity = "1"; };
        art.src = m.thumb;
      }
      art.style.display = "block";
      if (ico) ico.style.display = "none";
    } else if (art && owner?.path) {
      // No artwork: show the playing app's own icon rather than a note glyph.
      const key = `app:${owner.path}`;
      if (art.dataset.src !== key) {
        art.dataset.src = key;
        // Until (or unless) the icon arrives, never the previous track's cover.
        art.style.display = "none";
        if (ico) ico.style.display = "";
        dockApi.appIcon(owner.path).then((src) => { if (src && art.dataset.src === key) { art.src = src; art.style.opacity = "1"; art.style.display = "block"; if (ico) ico.style.display = "none"; } }).catch(() => {});
      }
    } else if (art) {
      // Playing something with no artwork → don't leave the previous track's
      // cover showing; fall back to the widget icon.
      art.style.display = "none";
      art.removeAttribute("data-src");
      if (ico) ico.style.display = "";
    }
  });
}

// System volume — the wheel changes it; the tile opens the mixer.
let lastVolumePct = NaN;
let volumeWheelTimer = null;
let volumeInfoPending = false;
function renderVolume(pct, muted) {
  lastVolumePct = Number(pct);
  eachWidget("volume", (el) => {
    setMetric(el, muted ? t("w.muted") : t("w.volume"), pct, `${t("w.volume")}: ${pct}%`);
    el.classList.toggle("muted", muted);
  });
}
export function paintVolume(volume) {
  if (volume && !S.hiddenState) renderVolume(volume.level, volume.muted);
}
function readVolumeFromTile(tile) {
  const vEl = tile?.querySelector(".w-ring-num");
  const dataValue = Number(vEl?.dataset.v);
  if (Number.isFinite(dataValue)) return dataValue;
  const textValue = parseInt(vEl?.textContent || "", 10);
  return Number.isFinite(textValue) ? textValue : NaN;
}
export function queueVolumeSet(next) {
  const pct = Math.max(0, Math.min(100, Math.round(next)));
  renderVolume(pct, false);
  clearTimeout(volumeWheelTimer);
  volumeWheelTimer = setTimeout(() => {
    dockApi.volumeSet(pct).then(() => volumeState.refresh()).catch(() => {});
  }, 70);
}
export function adjustVolumeFromWheel(deltaY, sourceTile) {
  let cur = Number.isFinite(lastVolumePct) ? lastVolumePct : readVolumeFromTile(sourceTile);
  if (!Number.isFinite(cur)) {
    if (volumeInfoPending) return;
    volumeInfoPending = true;
    volumeState.refresh()
      .then((volume) => {
        if (!volume) return;
        lastVolumePct = volume.level;
        adjustVolumeFromWheel(deltaY, sourceTile);
      })
      .catch(() => {})
      .finally(() => { volumeInfoPending = false; });
    return;
  }
  const step = volumeStep(deltaY);
  queueVolumeSet(cur + (deltaY > 0 ? -step : step));
}
