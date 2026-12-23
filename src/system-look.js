/* Applies the rules in look-model.js with what Windows reports right now.
   `paintedLook` turns a config into the one actually painted, so the dock,
   the notch and Settings all read their colours from one place. What Windows
   reports, the desktop picture included, comes from Rust (look.rs), which
   announces it only when it changes. */
import { observePlatformPreferences, platformSnapshot } from "./platform-preferences.js";
import { resolveLook } from "./look-model.js";

export { COLOR_SOURCES, SURFACE_COLORS, colorSource, surfaceColor } from "./look-model.js";

const systemTheme = matchMedia("(prefers-color-scheme: dark)");
// The notch floats over whatever is on the screen; the dock can step aside.
const overWindows = document.body?.classList.contains("notch-body") ?? false;

export function paintedLook(cfg) {
  return resolveLook(cfg, { platform: platformSnapshot(), systemDark: systemTheme.matches, overWindows });
}

/** Run `callback` whenever the painted colours may have changed: the accent,
 * the Windows mode, the taskbar setting, the app theme or the wallpaper. */
export function onLookChange(callback) {
  const stop = observePlatformPreferences(callback);
  systemTheme.addEventListener("change", callback);
  return () => { stop(); systemTheme.removeEventListener("change", callback); };
}
