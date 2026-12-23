/* Small color helpers shared by the dock and settings, so any accent — even a
   custom one — derives a sensible deep shade and readable contrast color. */

export function hexToRgb(hex) {
  let h = String(hex || "").trim().replace("#", "");
  if (h.length === 3) h = h.split("").map((c) => c + c).join("");
  if (h.length !== 6) return { r: 223, g: 170, b: 117 }; // Booki tan fallback
  return {
    r: parseInt(h.slice(0, 2), 16),
    g: parseInt(h.slice(2, 4), 16),
    b: parseInt(h.slice(4, 6), 16),
  };
}

export function rgbToHex({ r, g, b }) {
  const c = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
  return `#${c(r)}${c(g)}${c(b)}`;
}

/** `a` moved toward `b` by `amount` (0–1). */
export function mixHex(a, b, amount) {
  const x = hexToRgb(a);
  const y = hexToRgb(b);
  const at = (p, q) => p + (q - p) * amount;
  return rgbToHex({ r: at(x.r, y.r), g: at(x.g, y.g), b: at(x.b, y.b) });
}

/** Relative luminance (sRGB, 0–1). */
export function luminance(hex) {
  const { r, g, b } = hexToRgb(hex);
  const lin = (v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

/** Contrast ratio of two colours (1–21); 4.5 is comfortable text, 3 a mark. */
export function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const DARK_INK = "#241a10";
/** A readable text/icon color (dark or light) to sit on top of `hex`. White
 *  wins a near tie: it is what people expect on a strong colour. */
export function contrastOn(hex) {
  const white = contrast("#ffffff", hex);
  return white >= 4.5 || white >= contrast(DARK_INK, hex) ? "#ffffff" : DARK_INK;
}

/** The accent for thin things (a dot, a line, a small icon) on a light or a dark
 *  surface: itself when it shows there, else the nearest shade that does. */
export function accentMark(accent, dark) {
  const [surface, toward] = dark ? ["#2c2c2c", "#ffffff"] : ["#f3f3f3", "#000000"];
  for (let amount = 0; amount < 1; amount += 0.04) {
    const shade = mixHex(accent, toward, amount);
    if (contrast(shade, surface) >= 3) return shade;
  }
  return toward;
}

/** Set every accent variable from a single accent. */
export function applyAccent(root, accent, dark) {
  if (!accent) return;
  root.style.setProperty("--accent", accent);
  root.style.setProperty("--accent-mark", accentMark(accent, dark));
  root.style.setProperty("--accent-deep", mixHex(accent, "#000000", 0.2));
  root.style.setProperty("--accent-contrast", contrastOn(accent));
}
