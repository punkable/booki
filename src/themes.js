/* Whole looks to start from. The first come from your desktop picture: Rust
   finds the colours it is made of (src-tauri/src/colour.rs), and they change
   when it does. A theme is a colour and how much of it the bar takes; light or
   dark, the material, the size and the apps stay as they are. */
import { colorSource, surfaceColor } from "./look-model.js";
import { BOOKI_TAN } from "./palette.js";
import { resolveSurfaceStyle } from "./surface.js";
import { fromOklch, toOklch } from "./util-color.js";

export const own = (accent) => ({ colorSource: "custom", accent, surfaceColor: "accent", surfaceTint: "" });
const from = (source, fill, more) => ({ colorSource: source, surfaceColor: fill, surfaceTint: "", ...more });
const BOOKIS = [
  { id: "booki", patch: from("custom", "auto", { accent: BOOKI_TAN }) },
  { id: "windows", patch: from("windows", "auto", { surfaceStyle: "taskbar" }) },
  ...Object.entries({ sea: "#4f8ef7", plum: "#b86bd6", forest: "#4caf6e", coral: "#f2705f", honey: "#e3ab3a", rose: "#e8639b", mint: "#2bb6a3", lavender: "#8b8cf0", slate: "#8d96a3" }).map(([id, accent]) => ({ id, patch: own(accent) })),
];
/** Eleven, and the place of your own makes twelve. `wallpaper`: what Rust says
 *  of the picture. The one that follows it has its main colour, so the rest are
 *  the other ones. */
export function themesFor(wallpaper) {
  const main = wallpaper?.accent && toOklch(wallpaper.accent).h;
  const others = (wallpaper?.colours || []).filter((hex) => Math.abs((toOklch(hex).h - main + 540) % 360 - 180) > 24).slice(0, 3);
  const desk = wallpaper?.accent ? [{ id: "wallpaper", desk: true, patch: from("wallpaper", "wallpaper") }, ...others.map((accent) => ({ id: accent, desk: true, patch: own(accent) }))] : [];
  return [...desk, ...BOOKIS].slice(0, 11);
}

/** The theme in use; null for a colour of your own. */
export function activeTheme(cfg, themes) {
  const now = { colorSource: colorSource(cfg), surfaceColor: surfaceColor(cfg), accent: String(cfg?.accent || "").toLowerCase() };
  return themes.find(({ patch }) => patch.colorSource === now.colorSource
    && (now.colorSource !== "custom" || (patch.accent === now.accent && patch.surfaceColor === now.surfaceColor))) || null;
}

/** What to change to wear it. The taskbar style takes its colour from Windows:
 *  anything else needs another material to be seen. */
export function wear(patch, cfg) {
  return resolveSurfaceStyle(cfg) === "taskbar" && patch.colorSource !== "windows" ? { surfaceStyle: "glass", ...patch } : patch;
}
export const lookNow = (cfg) => Object.fromEntries(["surfaceStyle", "colorSource", "accent", "surfaceColor", "surfaceTint"].map((key) => [key, cfg[key]]));

/** A colour from a hue and how light it is (0–1), as vivid as it can be. */
export const colourAt = (hue, light) => fromOklch(0.42 + 0.48 * light, 0.2 * (1 - 0.5 * light), hue);
export const lightOf = (hex) => Math.max(0, Math.min(1, (toOklch(hex).l - 0.42) / 0.48));
export const surprise = (random = Math.random) => own(colourAt(random() * 360, 0.45 + random() * 0.3));

/** Which of ten families a colour is from, to call it by its name. */
const FAMILIES = [[15, "pink"], [42, "red"], [80, "orange"], [112, "yellow"], [165, "green"], [212, "teal"], [268, "blue"], [292, "indigo"], [325, "purple"], [361, "pink"]];
export function family(hex) {
  const { c, h } = toOklch(hex);
  return c < 0.03 ? "grey" : FAMILIES.find(([end]) => h < end)[1];
}
