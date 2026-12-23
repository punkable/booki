/* One material for the dock, the notch and their flyouts.

   Three styles, each visibly different:
   - taskbar: the Windows 11 taskbar. Its colour comes from Windows
     (look-model.js) and it stays nearly opaque, like the bar itself.
   - glass:   a light frost. Windows blurs what is behind and the fill stays
     thin, so the wallpaper shows through. `materialStrength` (0–100) only
     moves it within that thin range.
   - solid:   opaque, no effects.
   A saved "clear" finish is glass: it was the same gray as glass, only thinner.

   Older configs ("acrylic", "tinted", "mica", a notch-only `notchStyle`) are
   read as their closest style; the backend migrates them on load (config
   rev 11). */
import { contrast, luminance, mixHex } from "./util-color.js";

const SURFACE_STYLES = ["taskbar", "glass", "solid"];

/** Preset fill colours. Labels live in i18n (`tint.<id>`). */
// Booki's own fills: quiet darks, then quiet lights, each holding up as
// glass and as solid. Deep Mocha Mousse and Cloud Dancer come from the
// suggested palette.
export const SURFACE_TINT_PRESETS = [
  ["black", "#000000"],
  ["graphite", "#1c1c1c"],
  ["slate", "#2d2d30"],
  ["mocha", "#2b211c"],
  ["night", "#0b1a2a"],
  ["forest", "#13201a"],
  ["plum", "#221a2b"],
  ["white", "#f3f3f3"],
  ["cloud", "#f0eee9"],
  ["sand", "#efe6da"],
  ["mist", "#e6edf2"],
  ["blush", "#f3e8e6"],
];

const LEGACY_SURFACES = { acrylic: "glass", tinted: "glass", liquid: "glass", island: "glass", clear: "glass", windows: "solid", mica: "solid" };
const HEX = /^#[0-9a-fA-F]{6}$/;

/** Active style, accepting every value older builds wrote. */
export function resolveSurfaceStyle(cfg) {
  const raw = String(cfg?.surfaceStyle || cfg?.notchStyle || "").toLowerCase();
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

export function glassEffect(cfg) {
  return effectiveSurface(cfg) === "glass" && ["mica", "acrylic", "translucent"].includes(cfg?.glassEffect)
    ? cfg.glassEffect : "glass";
}

export function translucent(cfg) {
  return effectiveSurface(cfg) !== "solid";
}

/** Only the translucent styles ask Windows for a native blur. */
export function nativeBlurWanted(cfg) {
  return cfg?.nativeMaterial !== false && translucent(cfg) && glassEffect(cfg) !== "translucent";
}

/** Fill opacity over the blur. Glass follows the opacity slider, the
 * taskbar style matches the taskbar, clear lets the blur show; solid is
 * opaque. */
export function surfaceAlpha(cfg) {
  const style = effectiveSurface(cfg);
  if (style === "solid") return 1;
  if (style === "taskbar") return 0.82;
  // Glass is Windows 11 acrylic: a tint dense enough that text stays legible
  // over any wallpaper (the system flyouts sit around 0.6-0.8), and at the
  // default strength still thinner than the taskbar style.
  const strength = Math.max(0, Math.min(100, Number(cfg?.materialStrength ?? 60))) / 100;
  const [base, range] = { mica: [0.30, 0.4], acrylic: [0.38, 0.38], translucent: [0.50, 0.4], glass: [0.42, 0.4] }[glassEffect(cfg)];
  return Math.max(Math.round((base + strength * range) * 100) / 100, legibleAlpha(cfg));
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
  return Math.round(Math.min(1, Math.max(0.84, surfaceAlpha(cfg) + 0.18)) * 100) / 100;
}

/** What opens on top of a panel (a menu over a group, a notice) has Booki's own
 *  text behind it, so it is denser still. Close to opaque where nothing blurs. */
function overAlpha(cfg) {
  if (!translucent(cfg)) return 1;
  return glassEffect(cfg) === "translucent" ? 0.97 : Math.round(Math.max(0.92, panelAlpha(cfg)) * 100) / 100;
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
  const alpha = surfaceAlpha(cfg);
  const tint = resolveGlassTint(cfg);
  const ink = surfaceForeground(cfg);
  for (const el of [].concat(roots)) {
    if (!el?.style) continue;
    el.style.setProperty("--glass-alpha", String(alpha));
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
  body.dataset.effect = glassEffect(cfg);
  body.classList.toggle("surface-glass", style !== "solid");
  body.classList.toggle("surface-solid", style === "solid");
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
