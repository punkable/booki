/* What the dock and the notch paint, as pure rules (no Tauri, no DOM), so
   they are unit-tested in tests/colors-and-groups.test.mjs.

   Three separate choices, each with one job:
   - the style (`surfaceStyle`): "taskbar" looks like the Windows taskbar,
     "glass" is a light frost the wallpaper shows through, "solid" is
     opaque;
   - the fill (`surfaceColor`): "auto" (the style's own neutral), a touch of
     the "accent" or of the "wallpaper", or a colour picked by hand. The taskbar style ignores it and
     takes the taskbar's colour, as Windows paints it;
   - the accent (`colorSource`): Windows' accent, the wallpaper's colour or
     one picked by hand. It colours indicators and selection, never the fill. */
import { fromOklch, luminance, mixHex, toOklch } from "./util-color.js";
import { resolveSurfaceStyle } from "./surface.js";

export const COLOR_SOURCES = ["windows", "wallpaper", "custom"];
export const SURFACE_COLORS = ["auto", "accent", "wallpaper"];
const HEX = /^#[0-9a-f]{6}$/i;
// The Windows 11 taskbar's own fills in dark and light mode.
const TASKBAR_DARK = "#202020";
const TASKBAR_LIGHT = "#eeeeee";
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

/** The taskbar's fill: Windows paints it dark or light like its mode, and
 * with a deep shade of the accent when "show accent on taskbar" is on (dark
 * mode only, as in Windows). */
function taskbarFill(dark, platform) {
  const accent = HEX.test(platform?.accent || "") ? platform.accent.toLowerCase() : "";
  if (!dark) return TASKBAR_LIGHT;
  return platform?.accentOnTaskbar && accent ? mixHex(accent, "#000000", 0.45) : TASKBAR_DARK;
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
  // The taskbar style sits where the taskbar does, so it follows the Windows
  // mode (taskbar, Start), not the app mode, when the theme is left to the
  // system.
  let theme = style === "taskbar" && (cfg.theme || "system") === "system" && platform
    ? (platform.systemLight ? "light" : "dark")
    : cfg.theme;
  // A deliberately picked fill needs readable ink across the whole window.
  if (style !== "taskbar" && HEX.test(surfaceColor(cfg))) {
    theme = luminance(surfaceColor(cfg)) > 0.179 ? "light" : "dark";
  }
  const dark = themeIsDark(theme || "system", systemDark);
  const tone = dark ? "dark" : "light";
  let glassTint = "";
  if (style === "taskbar") glassTint = taskbarFill(dark, platform);
  else {
    const fill = surfaceColor(cfg);
    if (HEX.test(fill)) glassTint = fill;
    else if (fill === "accent" && HEX.test(accent || "")) glassTint = tinted(accent, dark);
    else if (fill === "wallpaper" && wall) glassTint = dark ? mixHex(wall, "#202020", 0.72) : mixHex(wall, "#ffffff", 0.72);
    else if (style === "glass") glassTint = GLASS_AUTO[tone];
  }
  return { ...cfg, accent, theme, surfaceStyle: style, glassTint, behind: behindGlass(cfg, picture, overWindows) };
}
