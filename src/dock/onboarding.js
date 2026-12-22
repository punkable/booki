/* First-run tips and the changelog after an update. */

import { dock as dockApi } from "../api.js";
import { t } from "../i18n.js";
import { openAddPanel } from "./add-flyout.js";
import { S } from "./state.js";
import { reframe } from "./frame.js";
import { setHidden, scheduleHide } from "./autohide.js";
import { dismissPop, placePop } from "./popovers.js";
import { persist } from "./config-sync.js";
import { uid, widgetLabel } from "./helpers.js";
import { render } from "./render.js";
import { firstDockApps } from "./first-dock.js";

/** A first dock that already looks like yours: the apps you use most, a
 *  clock and the trash, instead of an empty bar asking to be filled. Only on
 *  a true first run, and only from Windows' own usage count when usage
 *  suggestions are allowed. Returns whether anything was added. */
async function seedFirstDock() {
  if (S.cfg.pinned.some((p) => p.kind !== "separator")) return false;
  if (S.cfg.usageRecommendationsEnabled === false) return false;
  let used = [];
  try { used = (await dockApi.frequentApps(24)) || []; } catch (_) { return false; }
  const apps = firstDockApps(used).map((app) => ({ id: uid(), name: app.name, path: app.path, args: [], kind: "app" }));
  if (!apps.length) return false;
  S.cfg.pinned = [
    ...apps,
    { id: uid(), name: "", path: "", args: [], kind: "separator" },
    { id: uid(), name: widgetLabel("clock"), path: "", args: [], kind: "widget", widget: "clock" },
    { id: uid(), name: t("trash.name"), path: "", args: [], kind: "trash" },
  ];
  if (!(await persist())) return false;
  await render();
  reframe();
  return true;
}

// Show the changelog the first time the app opens after an update.
export async function checkChangelog() {
  try {
    // Don't open Settings "What's new" during first-run tips.
    if (!S.cfg.onboarded) return;
    const v = await dockApi.appVersion();
    if (v && S.cfg.seenVersion !== v) {
      // Patch releases are fixes: record them without opening Settings.
      const feature = (version) => String(version || "").split(".").slice(0, 2).join(".");
      const announce = feature(S.cfg.seenVersion) !== feature(v);
      S.cfg.seenVersion = v;
      if (!(await persist())) return;
      if (announce) dockApi.openChangelog();
    }
  } catch (_) {}
}

// One optional first action. The real gallery handles clicks and drags.
export async function maybeOnboard() {
  if (S.cfg.onboarded) return;
  await seedFirstDock();
  S.pinnedReveal = true;
  setHidden(false);
  const pop = document.createElement("div");
  pop.className = "coach";
  pop.setAttribute("role", "dialog");
  pop.setAttribute("aria-label", t("overhaul.addWidget"));
  pop.innerHTML = '<img src="/brand/svg/isotype.svg" width="40" height="40" alt="">' +
    '<span class="coach-text"></span><span class="coach-foot"><button type="button" class="coach-skip"></button>' +
    '<button type="button" class="coach-btn"></button></span>';
  pop.querySelector(".coach-text").textContent = t("guide.first");
  const skip = pop.querySelector(".coach-skip");
  const add = pop.querySelector(".coach-btn");
  skip.textContent = t("guide.skip");
  add.textContent = t("overhaul.addWidget");
  const finish = async (gallery) => {
    if (add.disabled) return;
    add.disabled = skip.disabled = true;
    S.cfg.onboarded = true;
    S.cfg.settingsIntroSeen = true;
    await persist();
    dismissPop(pop, () => {
      document.body.classList.remove("pop-open");
      S.pinnedReveal = false;
      reframe();
      if (gallery) openAddPanel(undefined, "widgets");
      else scheduleHide();
      checkChangelog();
    });
  };
  pop.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { e.stopPropagation(); finish(false); }
  });
  skip.addEventListener("click", () => finish(false));
  add.addEventListener("click", () => finish(true));
  placePop(pop);
  add.focus();
}
