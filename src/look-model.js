/* What the dock and the notch paint, as pure rules (no Tauri, no DOM), so
   they are unit-tested in tests/colors-and-groups.test.mjs.

   Three separate choices, each with one job:
   - the material (`surfaceStyle`, surface.js);
   - the fill (`surfaceColor`): "auto" (the material's own neutral, which for
     Mica has the tones of the picture), a touch of the "accent" or of the
     "wallpaper", or a colour picked by hand;
   - the accent (`colorSource`): Windows' accent, the wallpaper's colour or
     one picked by hand. It colours indicators and selection, never the fill. */
import { fromOklch, luminance, mixHex, toOklch } from "./util-color.js";
import { resolveSurfaceStyle } from "./surface.js";

export const COLOR_SOURCES = ["windows", "wallpaper", "custom"];
export const SURFACE_COLORS = ["auto", "accent", "wallpaper"];
const HEX = /^#[0-9a-f]{6}$/i;
// Windows 11 acrylic tints, one per theme: the light flyout fill and the
// dark one. Over the native blur they read as the system's own material.
const GLASS_AUTO = { dark: "#2c2c2c", light: "#fcfcfc" };

/** The style's neutral with a touch of a colour: a dock filled with the colour
 *  itself read as loud, and its text did not always hold. */
function tinted(hex, dark) {
  const { c, h } = toOklch(hex);
  const vivid = Math.min(1, c / 0.12);
  return dark ? fromOklch(0.235, 0.05 * vivid, h) : fromOklch(0.955, 0.03 * vivid, h);
}

export function colorSource(cfg) {
  return COLOR_SOURCES.includes(cfg?.colorSource) ? cfg.colorSource : "custom";
}

/** The fill choice. Configs saved before `surfaceColor` existed carry a
 * hand-picked glass colour in `surfaceTint`. */
export function surfaceColor(cfg) {
  const value = String(cfg?.surfaceColor ?? "").trim().toLowerCase();
  if (SURFACE_COLORS.includes(value) || HEX.test(value)) return value;
  const legacy = String(cfg?.surfaceTint ?? "").trim().toLowerCase();
  return HEX.test(legacy) ? legacy : "auto";
}

/** The theme a setting means now: "light", "dark" or "system". "auto" is light
 * by day (7:00–19:00) and dark by night. */
export function themeNow(theme) {
  if (theme !== "auto") return theme || "system";
  const hour = new Date().getHours();
  return hour >= 7 && hour < 19 ? "light" : "dark";
}

function themeIsDark(theme, systemDark) {
  const now = themeNow(theme);
  return now === "system" ? systemDark : now === "dark";
}

/** The darkest and lightest grey that can be behind the glass. A dock that
 * steps aside for windows only ever has the desktop picture there; any other
 * can have a white page or a black film. */
function behindGlass(cfg, wallpaper, overWindows) {
  const tones = !overWindows && cfg.autoHideMode === "smart" && wallpaper?.[cfg.edge || "bottom"];
  return tones && Number.isFinite(tones.dark) && Number.isFinite(tones.light) ? tones : { dark: 0, light: 255 };
}

/** Pure: a config and what Windows reports, its desktop picture included →
 * the config to paint, with `glassTint` (the fill colour, "" for the theme's),
 * the canonical `surfaceStyle` and what can be `behind` the glass. */
export function resolveLook(cfg, { platform = null, systemDark = false, overWindows = false } = {}) {
  if (!cfg) return cfg;
  const source = colorSource(cfg);
  const style = resolveSurfaceStyle(cfg);
  const windowsAccent = HEX.test(platform?.accent || "") ? platform.accent.toLowerCase() : "";
  const picture = platform?.wallpaper;
  const wall = HEX.test(picture?.accent || "") ? picture.accent.toLowerCase() : "";
  const accent = source === "windows" ? windowsAccent || wall || cfg.accent
    : source === "wallpaper" ? wall || windowsAccent || cfg.accent
    : cfg.accent;
  let theme = cfg.theme;
  // A deliberately picked fill needs readable ink across the whole window.
  if (HEX.test(surfaceColor(cfg))) {
    theme = luminance(surfaceColor(cfg)) > 0.179 ? "light" : "dark";
  }
  const dark = themeIsDark(theme || "system", systemDark);
  const tone = dark ? "dark" : "light";
  let glassTint = "";
  const fill = surfaceColor(cfg);
  if (HEX.test(fill)) glassTint = fill;
  else if (fill === "accent" && HEX.test(accent || "")) glassTint = tinted(accent, dark);
  else if (fill === "wallpaper" && wall) glassTint = dark ? mixHex(wall, "#202020", 0.72) : mixHex(wall, "#ffffff", 0.72);
  else if (style === "mica" && wall) glassTint = dark ? mixHex(wall, "#202020", 0.84) : mixHex(wall, "#f3f3f3", 0.84);
  else if (!["mica", "solid"].includes(style)) glassTint = GLASS_AUTO[tone];
  return { ...cfg, accent, theme, surfaceStyle: style, glassTint, behind: behindGlass(cfg, picture, overWindows) };
}
