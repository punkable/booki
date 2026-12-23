/* Booki's dock: starts it and ties its parts together. The parts live in
   ./dock/*.js; what they share, in ./dock/state.js. */
import "./dock/error-log.js";
import { config as configApi, dock as dockApi, isTauri, logMessage, onActivatePin, onConfigChanged, onDockMonitorChanged, onSendFiles, onLauncher, onLaunchIndex, onScene, onToggleDock } from "./api.js";
import { openAddPanel } from "./dock/add-flyout.js";
import { applyScene, pinOpen, setHidden, setupAutoHide } from "./dock/autohide.js";
import { hideTip } from "./dock/bar-tooltip.js";
import { applyAll, maybeSyncCtxMenu, persist, reloadConfig, wireConfigSync, pinsStarted } from "./dock/config-sync.js";
import { dockEl } from "./dock/dom.js";
import { cancelDrag, onPointerDown } from "./dock/edit-reorder.js";
import { setupFileDrop } from "./dock/file-drop.js";
import { closeStack } from "./dock/flyout.js";
import { checkScreenChange, forceReframe, reframe } from "./dock/frame.js";
import { takeBarActs } from "./dock/native-acts.js";
import { followBarEngine, isFirstPage } from "./dock/native-bar.js";
import { addToFolderFromDock, wireStackDragOut } from "./dock/group-ops.js";
import { launch, wireLaunch } from "./dock/launch.js";
import { openLauncher } from "./dock/launcher-flyout.js";
import { onDisplayPower, wireLiveWidgets } from "./dock/live-widgets.js";
import { openBackgroundMenu, openFileMenu, openGroupLook, openMenu } from "./dock/menus.js";
import { checkChangelog, maybeOnboard } from "./dock/onboarding.js";
import { launchChild, openPath } from "./dock/open-path.js";
import { addPaths, wirePinOps, removeItem } from "./dock/pin-ops.js";
import { startPluginUpdateChecks } from "./dock/plugin-updates.js";
import { render, wireRender } from "./dock/render.js";
import { lookAtWindows, setAttention } from "./dock/running-windows.js";
import { refreshOpenStack, wireStack } from "./dock/stack.js";
import { sendWithBlip } from "./dock/partner-actions.js";
import { followSuggestion, wireSuggestion } from "./dock/suggestion.js";
import { S } from "./dock/state.js";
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
    pinsStarted(S.cfg.pinned);
    S.cfg.pinned = normalizeGroups(S.cfg.pinned || []);
    await ensureLang(S.cfg.language); // load pt/fr/de before the first paint
    applyAll();
    await followBarEngine();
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
    let later = 0;
    onConfigChanged(function take(change) {
      clearTimeout(later);
      // Something Booki put right by itself waits while the dock is in use.
      if (change?.quiet && (S.dragging || S.press || S.stackOpen)) { later = setTimeout(take, 3000, change); return; }
      reloadConfig().catch((error) => logMessage("error", `dock reload failed: ${error}`));
    });
    // Another resolution, or the taskbar takes another space. The page's own
    // measures of the screen follow a moment later.
    for (const kind of ["display", "workarea"]) dockApi.onSystemChange(kind, () => setTimeout(checkScreenChange, 250));
    // Display power and taskbar attention (Windows only; the
    // listeners are inert elsewhere). Resume implies the display is on, so a
    // missed display-on can never leave the polls stopped.
    dockApi.onSystemChange("display-off", () => onDisplayPower(false));
    dockApi.onSystemChange("display-on", () => onDisplayPower(true));
    dockApi.onSystemChange("resume", () => onDisplayPower(true));
    dockApi.onSystemChange("attention", (event) => { setAttention(event?.payload); });
    if (isTauri) {
      dockApi.displayOn().then((on) => onDisplayPower(on !== false)).catch(() => {});
      dockApi.attentionWindows().then(handles => { setAttention(handles); }).catch(() => {});
    }
    onScene(applyScene);
    // It only comes when something changes: ask for what settled before now.
    if (isTauri) dockApi.sceneSnapshot().then((scene) => { if (scene) applyScene(scene); }).catch(() => {});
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
    await takeBarActs();
    followSuggestion();
    if (!isFirstPage()) {
      setTimeout(maybeSyncCtxMenu, 2500);
      logMessage("info", "dock page back");
      return;
    }
    // Keep the Explorer "Add to Booki" right-click menu in step with the
    // current groups + language (deferred: registry writes aren't urgent).
    // At sign-in Windows is starting everything at once: the dock is up, but
    // registry writes, the network update check and What's new wait until the
    // rush is over. A normal launch only waits for first paint.
    const atLogin = await dockApi.launchedAtLogin();
    setTimeout(maybeSyncCtxMenu, atLogin ? 30000 : 2500);
    setTimeout(checkUpdates, atLogin ? 90000 : 4000);
    startPluginUpdateChecks();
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
// Following the pointer to another display: recompute size and anchor there.
onDockMonitorChanged(() => requestAnimationFrame(forceReframe));

// Hand each module the calls it makes back into modules that import it
// (see `deps` there).
wireLiveWidgets({ lookAtWindows });
wireRender({ onPointerDown, openMenu, openBackgroundMenu, removeItem, openAddPanel });
wireUndoToast({ persist, refreshOpenStack });
wirePinOps({ refreshOpenStack });
wireConfigSync({ hideTip, closeStack, cancelDrag });
wireStack({ wireStackDragOut, openFileMenu, addToFolderFromDock, openMenu, openGroupLook });
wireLaunch({ hideTip });
wireSuggestion({ render: () => render().then(reframe), addPaths });

boot();
