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

/* Oklab, where equal steps look equal: a strip of hues keeps the same light
   all along, which HSL does not (its yellow glares and its blue is black). */
const toLinear = (v) => { const s = v / 255; return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
const toByte = (v) => 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);

/** `{ l, c, h }`: lightness (0–1), how vivid it is (0 is grey) and hue in degrees. */
export function toOklch(hex) {
  const { r, g, b } = hexToRgb(hex);
  const [x, y, z] = [toLinear(r), toLinear(g), toLinear(b)];
  const [l, m, s] = [0.4122214708 * x + 0.5363325363 * y + 0.0514459929 * z, 0.2119034982 * x + 0.6806995451 * y + 0.1073969566 * z,
    0.0883024619 * x + 0.2817188376 * y + 0.6299787005 * z].map(Math.cbrt);
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, c: Math.hypot(a, bb), h: (Math.atan2(bb, a) * 180 / Math.PI + 360) % 360 };
}

/** The colour, as vivid as the screen can show it at that light. */
export function fromOklch(l, c, h) {
  const at = (chroma) => {
    const a = chroma * Math.cos(h * Math.PI / 180), b = chroma * Math.sin(h * Math.PI / 180);
    const [x, y, z] = [l + 0.3963377774 * a + 0.2158037573 * b, l - 0.1055613458 * a - 0.0638541728 * b, l - 0.0894841775 * a - 1.291485548 * b].map((v) => v ** 3);
    return [4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z, -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z, -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z];
  };
  let chroma = c;
  while (chroma > 0 && at(chroma).some((v) => v < -0.0005 || v > 1.0005)) chroma = Math.max(0, chroma - 0.004);
  const [r, g, b] = at(chroma).map((v) => toByte(Math.max(0, v)));
  return rgbToHex({ r, g, b });
}

/** Relative luminance (sRGB, 0–1). */
export function luminance(hex) {
  const { r, g, b } = hexToRgb(hex);
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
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
