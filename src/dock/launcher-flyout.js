/* The quick launcher in the dock's flyout: opened by its global shortcut or
   from the dock's menu. What it can find is in launcher.js; what it can do to
   the PC, here. */
import { dock as dockApi } from "../api.js";
import { curLang, t } from "../i18n.js";
import { dndState, mediaState, volumeState } from "../live-state.js";
import { partner } from "../partners.js";
import { applyProfile } from "./apply-profile.js";
import { scheduleHide } from "./autohide.js";
import { persist } from "./config-sync.js";
import { dockEl, stackEl } from "./dom.js";
import { clearStackTint, closeStack, onFlyoutClose, showFlyout } from "./flyout.js";
import { buildLauncher } from "./launcher.js";
import { launcherMemory } from "./launcher-memory.js";
import { tickProductivity } from "./cards/time.js";
import { closeMenu } from "./menu-core.js";
import { launchChild, openPath } from "./open-path.js";
import { dictate } from "./partner-actions.js";
import { timerSeconds, toggleTimer } from "./productivity.js";
import { openStack } from "./stack.js";
import { S } from "./state.js";
import { openSystemPanel, openWidgetHub } from "./widget-editors.js";

function allPins(items = S.cfg.pinned) { return items.flatMap((item) => [item, ...allPins(item.children || [])]); }

/** Everything that can be done by name. A name says what it will do now. */
async function actions() {
  // Nothing on the dock may be following these, so ask when nobody knows.
  const now = (state) => (state.value !== undefined ? state.value : state.refresh().catch(() => null));
  const [hex, profiles, quiet, volume, song] = await Promise.all([partner("hex"), dockApi.profileList().catch(() => []), now(dndState), now(volumeState), now(mediaState)]);
  const focus = allPins().find((pin) => pin.kind === "widget" && pin.widget === "focus");
  const counting = !!focus?.style?.endsAt && timerSeconds(focus.style) > 0;
  const action = (id, glyph, name, run) => ({ id, glyph, name, run, keywords: t(`launcher.k.${id}`) });
  return [
    action("lock", "lock", t("launcher.lock"), () => dockApi.quickAction("lock")),
    action("sleep", "moon", t("launcher.sleep"), () => dockApi.quickAction("sleep")),
    quiet != null && action("dnd", quiet ? "bell" : "moon", t(quiet ? "launcher.dndOff" : "launcher.dndOn"), () => dockApi.quickAction(quiet ? "dnd-off" : "dnd-on")),
    volume && action("mute", "volume", t(volume.muted ? "launcher.unmute" : "launcher.mute"), () => dockApi.masterVolumeSet(volume.level, !volume.muted).then(() => volumeState.refresh())),
    song && action("media", song.playing ? "pause" : "play", t("w.playPause"), () => dockApi.mediaToggle()),
    focus && action("focus", counting ? "pause" : "timer", t(counting ? "launcher.focusPause" : "launcher.focusStart"), async () => { focus.style = toggleTimer(focus.style); await persist(); tickProductivity(); }),
    hex.installed && action("dictate", "mic", t("hex.dictate"), dictate),
    action("audio", "sliders", t("refine.audio"), () => openSystemPanel({ id: "__audio", widget: "volume" }, dockEl)),
    action("widgets", "grid", t("refine.hub"), openWidgetHub),
    action("settings", "settings", t("m.settings"), () => dockApi.openSettings()),
    ...(Array.isArray(profiles) ? profiles : []).filter((name) => name !== S.cfg.lastProfile).map((name) => ({ id: `profile:${name}`, glyph: "sparkles", name: `${t("launcher.profile")}: ${name}`, run: () => applyProfile(name) })),
    ...S.cfg.pinned.filter((pin) => pin.kind === "group").map((pin) => ({ id: pin.id, glyph: "folder", name: `${t("refine.openGroup")}: ${pin.name}`, run: () => { const tile = [...dockEl.children].find((el) => el.dataset.id === pin.id); if (tile) openStack(tile, pin); } })),
  ].filter(Boolean);
}

function open(entry, { reveal = false } = {}) {
  closeStack();
  if (entry.kind === "action") { Promise.resolve().then(entry.run).catch(() => dockApi.notify(t("overhaul.failed"), "")); return; }
  S.pinnedReveal = false;
  scheduleHide();
  if (reveal && entry.path) dockApi.openLocation(entry.path);
  else if (entry.kind === "window") dockApi.focusWindow(Number(entry.hwnd));
  else if (entry.kind === "file") openPath(entry);
  else launchChild({ ...entry, kind: entry.folder ? "folder" : "app" });
}

/** Type to open an app, a file or a window, to work something out, or to do
 *  something by name. */
export function openLauncher() {
  if (S.stackOpen && S.stackItemId === "__launcher") { closeStack(); return; }
  if (S.stackOpen) closeStack();
  closeMenu();
  clearStackTint();
  S.stackItemId = "__launcher";
  stackEl.classList.add("add-mode", "launcher-mode");
  stackEl.setAttribute("aria-label", t("launcher.title"));
  let relayout = () => {};
  const panel = buildLauncher(stackEl, {
    t,
    lang: curLang(),
    pinned: () => S.cfg.pinned,
    memory: S.cfg.usageRecommendationsEnabled === false ? null : launcherMemory,
    switchesToOpen: S.cfg.focusIfRunning !== false,
    listActions: actions,
    listWindows: () => dockApi.listWindows(),
    listInstalled: () => dockApi.listInstalledApps(),
    listFrequent: () => S.cfg.usageRecommendationsEnabled === false ? Promise.resolve([]) : dockApi.frequentApps(12),
    searchFiles: (query) => dockApi.searchFiles(query),
    appIcon: (path) => dockApi.appIcon(path),
    fileIcon: (path) => dockApi.fileThumbnail(path),
    copy: (text) => dockApi.copyText(text),
    open,
    close: closeStack,
    relayout: () => relayout(),
  });
  onFlyoutClose(panel.dispose);
  relayout = showFlyout(dockEl, { focus: panel.focus });
}
