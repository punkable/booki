/* Booki's dock: starts it and ties its parts together. The parts live in
   ./dock/*.js; what they share, in ./dock/state.js. */
import "./dock/error-log.js";
import { config as configApi, dock as dockApi, isTauri, logMessage, onActivatePin, onConfigChanged, onDesktop, onDockMonitorChanged, onFullscreen, onSendFiles, onLauncher, onLaunchIndex, onOcclusion, onToggleDock } from "./api.js";
import { openAddPanel } from "./dock/add-flyout.js";
import { onDesktopSignal, onFullscreenSignal, onOcclusionSignal, pinOpen, setHidden, setupAutoHide } from "./dock/autohide.js";
import { hideTip } from "./dock/bar-tooltip.js";
import { applyAll, maybeSyncCtxMenu, persist, reloadConfig, wireConfigSync, pinsStarted } from "./dock/config-sync.js";
import { dockEl } from "./dock/dom.js";
import { cancelDrag, onPointerDown } from "./dock/edit-reorder.js";
import { setupFileDrop } from "./dock/file-drop.js";
import { closeStack } from "./dock/flyout.js";
import { forceReframe, reframe } from "./dock/frame.js";
import { addToFolderFromDock, wireStackDragOut } from "./dock/group-ops.js";
import { launch, wireLaunch } from "./dock/launch.js";
import { openLauncher } from "./dock/launcher-flyout.js";
import { onDisplayPower, onEnergySaver, wireLiveWidgets } from "./dock/live-widgets.js";
import { openBackgroundMenu, openFileMenu, openGroupLook, openMenu } from "./dock/menus.js";
import { checkChangelog, maybeOnboard } from "./dock/onboarding.js";
import { launchChild, openPath } from "./dock/open-path.js";
import { pinsMayHaveChanged, startPinCare } from "./dock/pin-care.js";
import { addPaths, wirePinOps, removeItem } from "./dock/pin-ops.js";
import { startPluginUpdateChecks } from "./dock/plugin-updates.js";
import { render, wireRender } from "./dock/render.js";
import { setAttention, startRunningPoll } from "./dock/running-windows.js";
import { refreshOpenStack, wireStack } from "./dock/stack.js";
import { sendWithBlip } from "./dock/partner-actions.js";
import { followSuggestion, wireSuggestion } from "./dock/suggestion.js";
import { S } from "./dock/state.js";
import { observeSystem } from "./dock/system-observer.js";
import { wireUndoToast } from "./dock/undo-toast.js";
import { checkUpdates } from "./dock/updates.js";
import { openWidget } from "./dock/widget-editors.js";
import { enableFluentSelects } from "./fluent-select.js";
import { enableFluentTooltips } from "./fluent-tooltip.js";
import { ensureLang } from "./i18n.js";
import { watchLongTasks } from "./long-tasks.js";
import { normalizeGroups } from "./pins.js";
import "./dock/app-notices.js";
import "./dock/reminders.js";
import "./dock/bar-input.js";
import "./dock/dismiss.js";
import "./dock/measure.js";
import "./dock/presence.js";
import "./dock/party.js";

enableFluentSelects();
enableFluentTooltips();
watchLongTasks("dock");

// Kill native HTML5 drag inside the dock window. Icon tiles are <img> elements,
// which the browser lets you drag out as an image — dropping one on the desktop
// made Windows save a stray .png. All our dragging is pointer-event based, and
// incoming file drops from Explorer use Tauri's own channel (not webview
// dragstart), so suppressing this is purely the fix with no downside.
window.addEventListener("dragstart", (e) => e.preventDefault());

// Set once the listeners below are registered, so the boot retry after a
// failure later in boot() never registers them a second time.
let booted = false;
async function boot() {
  try {
    S.cfg = await configApi.get();
    S.cfg.pinned = normalizeGroups(S.cfg.pinned || []);
    pinsStarted();
    await ensureLang(S.cfg.language); // load pt/fr/de before the first paint
    applyAll();
    await render(); // render() starts widget polls when visible
    reframe();
    if (booted) return;
    booted = true;
    setupAutoHide();
    setupFileDrop();
    // Remove booting class to trigger the slide-in animation.
    document.body.classList.remove("booting");
    document.body.classList.add("boot-animate");
    setTimeout(() => document.body.classList.remove("boot-animate"), 500);
    onConfigChanged(() => reloadConfig().then(pinsMayHaveChanged).catch((error) => logMessage("error", `dock reload failed: ${error}`)));
    observeSystem(dockApi, { windows: (event) => { if (!S.hiddenState) S.appPollTick?.(false, event?.payload?.windows); } }, (support) => {
      const windowsChanged = !!S.nativeSupport.windows !== !!support.windows;
      S.nativeSupport = support;
      if (windowsChanged && !S.hiddenState) startRunningPoll();
    });
    // Display power, Energy Saver and taskbar attention (Windows only; the
    // listeners are inert elsewhere). Resume implies the display is on, so a
    // missed display-on can never leave the polls stopped.
    dockApi.onSystemChange("display-off", () => onDisplayPower(false));
    dockApi.onSystemChange("display-on", () => onDisplayPower(true));
    dockApi.onSystemChange("resume", () => onDisplayPower(true));
    dockApi.onSystemChange("energy-saver", (event) => onEnergySaver(!!event?.payload));
    dockApi.onSystemChange("attention", (event) => { setAttention(event?.payload); });
    if (isTauri) {
      dockApi.powerStatus().then((s) => { if (s) { onEnergySaver(!!s.energySaver); onDisplayPower(s.displayOn !== false); } }).catch(() => {});
      dockApi.attentionWindows().then(handles => { setAttention(handles); }).catch(() => {});
    }
    onOcclusion(onOcclusionSignal);
    onDesktop(onDesktopSignal);
    onFullscreen(onFullscreenSignal);
    // Those events only carry changes: ask for whatever settled before now.
    if (isTauri) dockApi.sceneSnapshot().then((scene) => {
      if (scene?.occluded) onOcclusionSignal(true);
      if (scene?.desktop) onDesktopSignal(true);
      if (scene?.fullscreen) onFullscreenSignal(true);
    }).catch(() => {});
    // Files left on the notch, on their way to another device.
    onSendFiles((paths) => { if (S.hiddenState) pinOpen(); return sendWithBlip(paths); });
    // Tray / global hotkey: tuck or summon through the same hide/reveal path
    // the notch uses so JS hiddenState stays in sync with the native windows.
    onToggleDock(() => {
      if (S.fullscreen) return;
      if (S.hiddenState) pinOpen();
      else setHidden(true);
    });
    // Quick launcher shortcut: summon the dock if tucked, then open the search.
    onLauncher(() => {
      if (S.fullscreen) return;
      if (S.hiddenState) pinOpen();
      openLauncher();
    });
    // Position hotkeys (modifier+1…9): launch the Nth item on the bar.
    onLaunchIndex((i) => {
      const items = S.cfg.pinned.filter((p) => p.kind !== "separator");
      const item = items[i];
      if (!item) return;
      const el = dockEl.querySelector(`.tile[data-id="${item.id}"]`);
      if (el) launch(el, item);
      else if (item.path) openPath(item);
    });
    // A pin's own shortcut: open it wherever it lives, or close it again.
    onActivatePin((id) => {
      if (S.fullscreen) return;
      const parent = S.cfg.pinned.find((p) => p.id === id || (p.children || []).some((c) => c.id === id));
      if (!parent) return;
      const item = parent.id === id ? parent : parent.children.find((c) => c.id === id);
      const tile = dockEl.querySelector(`.tile[data-id="${CSS.escape(parent.id)}"]`) || dockEl;
      const opens = ["group", "folder", "widget"].includes(item.kind);
      if (opens && S.hiddenState) pinOpen();
      if (parent === item) launch(tile, item);
      else if (item.kind === "widget") openWidget(item, tile);
      else launchChild(item);
    });
    // Keep the Explorer "Add to Booki" right-click menu in step with the
    // current groups + language (deferred: registry writes aren't urgent).
    // At sign-in Windows is starting everything at once: the dock is up, but
    // registry writes, the network update check and What's new wait until the
    // rush is over. A normal launch only waits for first paint.
    const atLogin = await dockApi.launchedAtLogin();
    setTimeout(maybeSyncCtxMenu, atLogin ? 30000 : 2500);
    setTimeout(checkUpdates, atLogin ? 90000 : 4000);
    followSuggestion();
    startPinCare(atLogin ? 60000 : 5000);
    // First-run tips first; changelog only after the user is past onboarding.
    setTimeout(() => {
      if (!S.cfg.onboarded) maybeOnboard();
      else checkChangelog();
    }, atLogin ? 20000 : 800);
    logMessage("info", `dock booted ok (pinned=${S.cfg.pinned.length})`);
  } catch (err) {
    logMessage("error", `boot failed: ${err}`);
    // Self-heal: a transient failure (e.g. the backend not ready yet) shouldn't
    // leave a dead dock. Retry once after a short beat before giving up.
    if (!boot.retried) {
      boot.retried = true;
      setTimeout(boot, 1500);
    }
  }
}

// Long sessions deserve the pill too — re-check every 4 h, not just at boot.
setInterval(checkUpdates, 4 * 3600 * 1000);
startPluginUpdateChecks();
// Following the pointer to another display: recompute size and anchor there.
onDockMonitorChanged(() => requestAnimationFrame(forceReframe));

// Hand each module the calls it makes back into modules that import it
// (see `deps` there).
wireLiveWidgets({ startRunningPoll });
wireRender({ onPointerDown, openMenu, openBackgroundMenu, removeItem, openAddPanel });
wireUndoToast({ persist, refreshOpenStack });
wirePinOps({ refreshOpenStack });
wireConfigSync({ hideTip, closeStack, cancelDrag, pinsMayHaveChanged });
wireStack({ wireStackDragOut, openFileMenu, addToFolderFromDock, openMenu, openGroupLook });
wireLaunch({ hideTip });
wireSuggestion({ render: () => render().then(reframe), addPaths });

boot();
