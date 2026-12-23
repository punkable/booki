/* Applies accent color, theme and dock edge to the document. */

import { applySurfaceVars, surfaceForeground } from "./surface.js";
import { applyMaterial } from "./material.js";
import { applyAccent } from "./util-color.js";
import { themeNow } from "./look-model.js";
import { onLookChange, paintedLook } from "./system-look.js";

let autoTimer = null;
let latestConfig = null;
// Windows preferences, the accent or the wallpaper changed: repaint with
// the colours they now give.
onLookChange(repaint);

function repaint() {
  if (!latestConfig) return;
  applyTheme(latestConfig);
  const look = paintedLook(latestConfig);
  if (document.body.classList.contains("settings-body")) applySurfaceVars(look);
  else applyMaterial(look);
}

export function applyTheme(cfg) {
  latestConfig = cfg;
  const root = document.documentElement;
  const look = paintedLook(cfg);
  const settings = document.body.classList.contains("settings-body");
  // Settings is an app window, so "system" follows the Windows app mode
  // there; only the dock and the notch follow the taskbar's mode.
  let resolved = themeNow(settings ? cfg.theme : look.theme);
  // A glass colour that forces its own ink (Dark glass, the taskbar's
  // colour) fills the bar, its menus and its flyouts alike. Paint the whole
  // window in the matching theme so no light-theme ink, hover or widget
  // plate lands on a dark fill (or the reverse).
  const ink = settings ? "" : surfaceForeground(look);
  if (ink) resolved = ink === "#1b1b1b" ? "light" : "dark";
  if (resolved === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", resolved);
  }
  applyAccent(root, look.accent, resolved === "system" ? matchMedia("(prefers-color-scheme: dark)").matches : resolved === "dark");
  // While in auto mode, re-check every few minutes so day/night flips live.
  clearInterval(autoTimer);
  if (look.theme === "auto") {
    // The fill and its ink change with it, not only the page's colours.
    autoTimer = setInterval(() => { if (themeNow("auto") !== root.dataset.theme) repaint(); }, 5 * 60 * 1000);
  }
}

export function applyEdge(cfg) {
  const body = document.body;
  ["edge-bottom", "edge-top", "edge-left", "edge-right"].forEach((c) =>
    body.classList.remove(c)
  );
  body.classList.add(`edge-${cfg.edge || "bottom"}`);
}
