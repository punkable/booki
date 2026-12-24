/* One material for the dock, the notch and their flyouts. The same rules as
   the dock drawn by Rust (src-tauri/src/bar/skin.rs):
   - glass: a thin, polished pane, with what is behind blurred and vivid;
   - acrylic: Windows' own, blurred under a dense, matt fill with its grain;
   - clear: hardly any fill, and what is behind stays sharp;
   - mica:  opaque, in the tones of the desktop picture;
   - solid: one plain colour;
   - none:  no bar at all, the icons alone.
   `materialStrength` (0–100) is how dense glass and clear are. */
import { contrast, luminance, mixHex } from "./util-color.js";

export const SURFACE_STYLES = ["glass", "acrylic", "mica", "clear", "solid", "none"];

const LEGACY_SURFACES = { windows: "solid", taskbar: "acrylic" };
const HEX = /^#[0-9a-fA-F]{6}$/;

/** Active style, accepting every value older builds wrote. */
export function resolveSurfaceStyle(cfg) {
  const raw = String(cfg?.surfaceStyle || cfg?.notchStyle || "").toLowerCase();
  // A material apart was a second style until 2.1.
  if (raw === "glass" && cfg?.glassEffect === "translucent") return "clear";
  if (raw === "glass" && ["mica", "acrylic"].includes(cfg?.glassEffect)) return cfg.glassEffect;
  if (SURFACE_STYLES.includes(raw)) return raw;
  return LEGACY_SURFACES[raw] || "glass";
}

/** System accessibility preferences apply without rewriting the saved finish. */
export function transparencyReduced(cfg) {
  return !!cfg?.reduceTransparency
    || (typeof document !== "undefined" && document.documentElement.hasAttribute("data-reduce-transparency"))
    || (typeof matchMedia === "function" && matchMedia("(prefers-reduced-transparency: reduce)").matches);
}

/** The style actually painted: reduced transparency always paints solid. */
function effectiveSurface(cfg) {
  return transparencyReduced(cfg) ? "solid" : resolveSurfaceStyle(cfg);
}

/** What is behind can be seen, blurred or not. */
export function translucent(cfg) {
  return !["mica", "solid"].includes(effectiveSurface(cfg));
}

/** Too thin for words: what has them brings its own ground. */
export function thin(cfg) {
  return ["clear", "none"].includes(effectiveSurface(cfg));
}

/** Glass and acrylic ask Windows for a blur. */
export function nativeBlurWanted(cfg) {
  return cfg?.nativeMaterial !== false && ["glass", "acrylic"].includes(effectiveSurface(cfg));
}

/** How much of the fill covers what is behind. */
export function surfaceAlpha(cfg) {
  const style = effectiveSurface(cfg);
  const strength = Math.max(0, Math.min(100, Number(cfg?.materialStrength ?? 60))) / 100;
  if (style === "none") return 0;
  if (style === "clear") return Math.round((0.06 + strength * 0.4) * 100) / 100;
  if (style === "glass") return Math.round((0.14 + strength * 0.42) * 100) / 100;
  if (style !== "acrylic") return 1;
  return Math.max(Math.round((0.42 + strength * 0.4) * 100) / 100, legibleAlpha(cfg));
}

/** The ground under what has words on a thin bar. */
export function underAlpha(cfg) {
  if (thin(cfg)) return Math.max(0.62, legibleAlpha(cfg));
  // With the fill over it, as much as its words need.
  if (effectiveSurface(cfg) !== "glass") return 0;
  return Math.round(Math.max(0, 1 - (1 - legibleAlpha(cfg)) / (1 - surfaceAlpha(cfg))) * 100) / 100;
}

/** The thinnest fill its text can be read on, whatever can be `behind` the
 * glass (look-model.js). The slider moves above it, never below. */
const thinnest = new Map();
function legibleAlpha(cfg) {
  const tint = resolveGlassTint(cfg), { behind } = cfg || {};
  if (!tint || !behind) return 0;
  const ink = surfaceForeground(cfg);
  // Light ink fears a light backdrop, dark ink a dark one.
  const grey = ink === INK_LIGHT ? behind.light : behind.dark;
  const key = `${tint}${grey}`;
  if (!thinnest.has(key)) {
    const backdrop = `#${Math.round(grey).toString(16).padStart(2, "0").repeat(3)}`;
    // A widget's text sits on a plate of the ink itself, light on a dark bar.
    const plate = ink === INK_LIGHT ? 0.07 : 0;
    let alpha = 0;
    while (alpha < 1 && contrast(ink, mixHex(mixHex(backdrop, tint, alpha), ink, plate)) < 4.5) alpha = Math.round((alpha + 0.01) * 100) / 100;
    if (thinnest.size > 32) thinnest.clear();
    thinnest.set(key, alpha);
  }
  return thinnest.get(key);
}

/** Menus and flyouts carry text, so they never get thinner than this. */
function panelAlpha(cfg) {
  if (thin(cfg)) return 0.96;
  return Math.round(Math.min(1, Math.max(0.84, surfaceAlpha(cfg) + 0.18)) * 100) / 100;
}

/** What opens on top of a panel (a menu over a group, a notice) has Booki's own
 *  text behind it, so it is denser still. Close to opaque where nothing blurs. */
function overAlpha(cfg) {
  if (!translucent(cfg)) return 1;
  return thin(cfg) ? 0.97 : Math.round(Math.max(0.92, panelAlpha(cfg)) * 100) / 100;
}

/** Fill colour (`#rrggbb`), or "" for the theme surface. A painted look
 * (look-model.js) carries it in `glassTint`; a raw config only knows a
 * colour picked by hand. */
export function resolveGlassTint(cfg) {
  if (cfg && "glassTint" in cfg) return HEX.test(cfg.glassTint || "") ? cfg.glassTint.toLowerCase() : "";
  const picked = String(cfg?.surfaceColor || cfg?.surfaceTint || "").trim();
  return HEX.test(picked) ? picked.toLowerCase() : "";
}

/** CSS colour for previews. */
export function glassFillColor(cfg) {
  return resolveGlassTint(cfg) || "var(--surface-tint)";
}

const INK_DARK = "#1b1b1b";
const INK_LIGHT = "#f2f2f2";
/** Ink that stays readable on the fill colour, whatever the theme. */
export function surfaceForeground(cfg) {
  const tint = resolveGlassTint(cfg);
  return tint ? (luminance(tint) > 0.179 ? INK_DARK : INK_LIGHT) : "";
}

/** body.surface-glass (translucent) or body.surface-solid, body.look-<style>,
 * and the variables every surface reads. */
export function applySurfaceVars(cfg, roots = [document.documentElement, document.body]) {
  const style = effectiveSurface(cfg);
  // The notch has words right on it.
  const notch = document.body.classList.contains("notch-body") && underAlpha(cfg) > 0;
  const alpha = notch ? 0.94 : surfaceAlpha(cfg);
  const tint = resolveGlassTint(cfg);
  const ink = surfaceForeground(cfg);
  for (const el of [].concat(roots)) {
    if (!el?.style) continue;
    el.style.setProperty("--glass-alpha", String(alpha));
    el.style.setProperty("--under-alpha", String(underAlpha(cfg)));
    el.style.setProperty("--panel-alpha", String(panelAlpha(cfg)));
    el.style.setProperty("--over-alpha", String(overAlpha(cfg)));
    if (tint) el.style.setProperty("--glass-tint", tint);
    else el.style.removeProperty("--glass-tint");
    if (ink) el.style.setProperty("--surface-ink", ink);
    else el.style.removeProperty("--surface-ink");
    // The panels' own controls (a select, a scrollbar) follow the ink too.
    if (ink) el.style.setProperty("--panel-color-scheme", ink === INK_DARK ? "light" : "dark");
    else el.style.removeProperty("--panel-color-scheme");
  }
  const body = document.body;
  body.classList.toggle("surface-glass", translucent(cfg));
  body.classList.toggle("surface-solid", !translucent(cfg));
  for (const s of SURFACE_STYLES) body.classList.toggle(`look-${s}`, s === style);
  body.classList.toggle("reduce-transparency", transparencyReduced(cfg));
  // A custom fill can force the opposite ink of the theme; widget plates
  // follow the ink, not the theme (see widgets.css).
  if (ink) body.dataset.ink = ink === INK_DARK ? "dark" : "light";
  else delete body.dataset.ink;
  return alpha;
}

/** Shared bar radius: the tile rounding plus the bar's 8px inset. */
export function dockRadius(cfg) {
  const radius = Number(cfg?.cornerRadius ?? 12);
  return Math.max(0, Number.isFinite(radius) ? radius : 12) + 8;
}

/* One patch per style; a style never changes layout or theme. */
export const FINISH_PRESETS = SURFACE_STYLES.map((id) => ({ id, patch: { surfaceStyle: id } }));

/** Which style a config uses, for the picker's selected state. */
export function activeFinish(cfg) {
  return resolveSurfaceStyle(cfg);
}
