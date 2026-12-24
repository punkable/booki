/* The dock's style, fill and accent (each from its own source), the
   suggested palette, and dragging apps into a group's members in Settings. */
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { serveDist, launchBrowser, openPage, makeConfig, waitForAsyncCondition } from "./harness.mjs";
import { resolveLook, colorSource, surfaceColor } from "../src/look-model.js";
import { ACCENT_PALETTE, paletteEntry } from "../src/palette.js";
import { placePin } from "../src/pins.js";

const app = (id, name) => ({ id, kind: "app", name, path: `C:/${name}.exe`, args: [] });

const PLATFORM = (over = {}) => ({ accent: "#0078d4", accentOnTaskbar: false, systemLight: false, ...over });

test("the accent comes from its own source and never decides the dock's fill", () => {
  const cfg = { colorSource: "custom", accent: "#a47864", theme: "dark", surfaceStyle: "glass", surfaceColor: "auto" };
  const custom = resolveLook(cfg, { platform: PLATFORM({ accentOnTaskbar: true, wallpaper: { accent: "#336699" } }) });
  assert.equal(custom.accent, "#a47864");
  assert.equal(custom.glassTint, "#2c2c2c", "dark glass is the Windows 11 dark acrylic tint");
  const windows = resolveLook({ ...cfg, colorSource: "windows" }, { platform: PLATFORM({ accentOnTaskbar: true }) });
  assert.equal(windows.accent, "#0078d4");
  assert.equal(windows.glassTint, custom.glassTint, "following the Windows accent leaves the fill alone");
  // No Windows accent: fall back to the wallpaper, then to the picked accent.
  assert.equal(resolveLook({ ...cfg, colorSource: "windows" }, { platform: PLATFORM({ accent: null, wallpaper: { accent: "#336699" } }) }).accent, "#336699");
  assert.equal(resolveLook({ ...cfg, colorSource: "windows" }, { platform: null }).accent, "#a47864");
  assert.equal(colorSource({}), "custom");
  assert.equal(colorSource({ colorSource: "nonsense" }), "custom");
});

test("Mica takes the tones of the desktop picture unless another colour is chosen", () => {
  const cfg = { colorSource: "custom", accent: "#dfaa75", theme: "dark", surfaceStyle: "mica", surfaceColor: "auto" };
  const blue = resolveLook(cfg, { platform: PLATFORM({ wallpaper: { accent: "#336699" } }) }).glassTint;
  const red = resolveLook(cfg, { platform: PLATFORM({ wallpaper: { accent: "#993333" } }) }).glassTint;
  assert.match(blue, /^#[0-9a-f]{6}$/);
  assert.notEqual(blue, red);
  assert.equal(resolveLook({ ...cfg, surfaceColor: "#123456" }, { platform: PLATFORM() }).glassTint, "#123456");
  assert.equal(resolveLook({ ...cfg, surfaceStyle: "solid" }, { platform: PLATFORM({ wallpaper: { accent: "#336699" } }) }).glassTint, "", "solid is the theme's plain colour");
});

test("each material does something else with what is behind", async () => {
  const { nativeBlurWanted, surfaceAlpha, underAlpha, SURFACE_STYLES } = await import("../src/surface.js");
  const of = (check) => Object.fromEntries(SURFACE_STYLES.map((surfaceStyle) => [surfaceStyle, check({ surfaceStyle, materialStrength: 60 })]));
  const alpha = of(surfaceAlpha);
  assert.ok(alpha.none === 0 && alpha.clear > 0 && alpha.clear < 0.4 && alpha.acrylic > 0.6 && alpha.acrylic < 0.9 && alpha.glass < alpha.acrylic - 0.2, JSON.stringify(alpha));
  assert.ok(alpha.mica === 1 && alpha.solid === 1);
  assert.deepEqual(of(nativeBlurWanted), { glass: true, acrylic: true, mica: false, clear: false, solid: false, none: false });
  const under = of(underAlpha);
  assert.ok(under.clear > 0.6 && under.none > 0.6 && !under.acrylic && !under.solid, "what has words brings its own ground on a thin bar");
});

test("acrylic is never thinner than its text can be read on, and is thin where the picture lets it", async () => {
  const { surfaceAlpha, surfaceForeground, underAlpha } = await import("../src/surface.js");
  const { contrast, mixHex } = await import("../src/util-color.js");
  const thin = { surfaceStyle: "acrylic", materialStrength: 0, autoHideMode: "smart", edge: "bottom" };
  const at = (cfg, dark, light, extra = {}) => surfaceAlpha(resolveLook({ ...thin, ...cfg }, { platform: PLATFORM({ wallpaper: { accent: null, bottom: { dark, light } } }), ...extra }));
  // A white page can be behind a dock that stays over windows.
  for (const theme of ["dark", "light"]) for (const surfaceColor of ["auto", "#000000", "#221a2b", "#efe6da"]) {
    const look = resolveLook({ ...thin, theme, surfaceColor, autoHideMode: "off" }, { platform: PLATFORM() });
    for (const behind of ["#ffffff", "#000000"]) {
      const ratio = contrast(surfaceForeground(look), mixHex(behind, look.glassTint, surfaceAlpha(look)));
      assert.ok(ratio >= 4.5, `${theme} ${surfaceColor} over ${behind}: ${ratio.toFixed(2)}`);
    }
  }
  assert.ok(at({ theme: "dark" }, 5, 40) < at({ theme: "dark" }, 5, 250), "a dark picture needs less");
  assert.ok(at({ theme: "light" }, 200, 250) < at({ theme: "light" }, 0, 250), "and so does a light one under dark ink");
  // The notch floats over windows whatever the dock does.
  // Glass is thinner: what has words brings the rest.
  const glass = resolveLook({ ...thin, surfaceStyle: "glass", theme: "dark", autoHideMode: "off" }, { platform: PLATFORM() });
  const both = 1 - (1 - surfaceAlpha(glass)) * (1 - underAlpha(glass));
  assert.ok(contrast(surfaceForeground(glass), mixHex("#ffffff", glass.glassTint, both)) >= 4.45, `${both}`);
  assert.equal(at({ theme: "dark" }, 5, 40, { overWindows: true }), at({ theme: "dark", autoHideMode: "off" }, 5, 40));
});

test("the accent is seen as a thin line on both themes, and its buttons can be read", async () => {
  const { accentMark, contrast, contrastOn } = await import("../src/util-color.js");
  for (const { name, hex } of ACCENT_PALETTE) {
    assert.ok(contrast(accentMark(hex, true), "#2c2c2c") >= 3, `${name} on dark`);
    assert.ok(contrast(accentMark(hex, false), "#f3f3f3") >= 3, `${name} on light`);
    assert.ok(contrast(contrastOn(hex), hex) >= 4, `${name} button`);
  }
  assert.equal(accentMark("#dfaa75", true), "#dfaa75", "Booki's tan already shows on dark");
});

test("the fill can follow the wallpaper, the accent or a picked colour", () => {
  const cfg = { colorSource: "custom", accent: "#3366cc", theme: "dark", surfaceStyle: "glass" };
  const lum = (hex) => [1, 3, 5].reduce((sum, i) => sum + parseInt(hex.slice(i, i + 2), 16), 0);
  const wallDark = resolveLook({ ...cfg, surfaceColor: "wallpaper" }, { platform: { wallpaper: { accent: "#33cc66" } } }).glassTint;
  const wallLight = resolveLook({ ...cfg, theme: "light", surfaceColor: "wallpaper" }, { platform: { wallpaper: { accent: "#33cc66" } } }).glassTint;
  assert.ok(lum(wallDark) < lum("#33cc66") && lum(wallLight) > lum("#33cc66"), "darker on dark, lighter on light");
  const accent = resolveLook({ ...cfg, surfaceColor: "accent" }, {}).glassTint;
  assert.ok(lum(accent) < lum("#3366cc"));
  assert.equal(resolveLook({ ...cfg, surfaceColor: "#223344" }, {}).glassTint, "#223344");
  // Before the wallpaper is sampled, the style's own tint stands in.
  assert.equal(resolveLook({ ...cfg, surfaceColor: "wallpaper" }, {}).glassTint, "#2c2c2c");
  // Configs from before rev 11 carry the picked colour in surfaceTint.
  assert.equal(surfaceColor({ surfaceTint: "#0B1A2A" }), "#0b1a2a");
  assert.equal(surfaceColor({ surfaceColor: "nonsense" }), "auto");
});

test("older finishes read as their closest style", async () => {
  const { resolveSurfaceStyle, resolveGlassTint } = await import("../src/surface.js");
  for (const style of ["acrylic", "mica", "clear", "none"]) assert.equal(resolveSurfaceStyle({ surfaceStyle: style }), style);
  assert.equal(resolveSurfaceStyle({ surfaceStyle: "taskbar" }), "acrylic");
  assert.equal(resolveSurfaceStyle({ surfaceStyle: "glass", glassEffect: "translucent" }), "clear");
  assert.equal(resolveSurfaceStyle({ surfaceStyle: "glass", glassEffect: "mica" }), "mica");
  assert.equal(resolveGlassTint({ glassTint: "#ABCDEF" }), "#abcdef");
  assert.equal(resolveGlassTint({ surfaceColor: "#123456" }), "#123456");
  assert.equal(resolveGlassTint({ surfaceColor: "auto" }), "");
});

test("the suggested palette is unique, valid and led by Booki's tan", () => {
  assert.equal(ACCENT_PALETTE[0].hex, "#dfaa75");
  const hexes = ACCENT_PALETTE.map((entry) => entry.hex);
  assert.equal(new Set(hexes).size, hexes.length);
  for (const entry of ACCENT_PALETTE) {
    assert.match(entry.hex, /^#[0-9a-f]{6}$/);
    if (entry.code) assert.match(entry.code, /^\d{2}-\d{4}$/);
  }
  assert.equal(paletteEntry("#A47864").name, "Mocha Mousse");
  assert.equal(paletteEntry("#123456"), null);
});

test("an app can be placed between a group's members", () => {
  const group = { id: "g", kind: "group", name: "Work", children: [app("a", "A"), app("b", "B")] };
  const next = placePin([group, app("c", "C")], app("c", "C"), { groupId: "g", beforeId: "b" });
  assert.deepEqual(next.map((p) => p.id), ["g"]);
  assert.deepEqual(next[0].children.map((p) => p.id), ["a", "c", "b"]);
  // Reordering inside the same group.
  const moved = placePin(next, next[0].children[2], { groupId: "g", beforeId: "a" });
  assert.deepEqual(moved[0].children.map((p) => p.id), ["b", "a", "c"]);
});

test("the Settings window lets HTML drag and drop reach the page on Windows", () => {
  const source = readFileSync(new URL("../src-tauri/src/settings_window.rs", import.meta.url), "utf8");
  const builder = source.slice(source.indexOf('WebviewWindowBuilder::new(app, "settings"'));
  assert.match(builder.slice(0, builder.indexOf(".build()")), /\.disable_drag_drop_handler\(\)/);
});

const { srv, port } = await serveDist();
const browser = await launchBrowser();
test.after(async () => { await browser.close(); srv.close(); });

test("themes come from the wallpaper and from Booki, are tried by resting on one, and can be your own", async () => {
  const platform = `{ window.EyeDropper = class { open() { return Promise.resolve({ sRGBHex: "#30A46C" }); } };
    const old = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (c, a) => c === "platform_capabilities"
    ? Promise.resolve({ build: 22631, systemBackdrop: true, highContrast: false, animations: true, transparency: true, accent: "#0078d4", accentOnTaskbar: false, systemLight: true,
        wallpaper: { accent: "#de8e69", colours: ["#55b0df", "#de8e69"], top: { dark: 0, light: 255 }, bottom: { dark: 0, light: 255 }, left: { dark: 0, light: 255 }, right: { dark: 0, light: 255 } } })
    : old(c, a); }`;
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ accent: "#dfaa75", surfaceColor: "auto", surfaceStyle: "glass", theme: "dark", iconSize: 52 }), viewport: { width: 1200, height: 900 }, initScript: platform });
  const saved = (keys) => page.evaluate(async (names) => { const cfg = await window.__TAURI__.core.invoke("get_config"); return names.map((name) => cfg[name]); }, keys);
  await page.getByRole("navigation").getByRole("button", { name: "Appearance", exact: true }).click();
  const theme = (name) => page.getByRole("radiogroup", { name: "Themes", exact: true }).getByRole("radio", { name, exact: true });
  const hue = page.getByRole("slider", { name: "Hue", exact: true });
  const bar = () => page.locator(".look-preview .live-preview-bar").evaluate((el) => el.style.background);
  await theme("Blue").waitFor();
  assert.equal(await page.locator(".theme-tile").count(), 12);
  assert.equal(await theme("Orange").count(), 0, "the wallpaper's main colour is already the one that follows it");
  assert.equal(await theme("Booki").getAttribute("aria-checked"), "true");
  assert.equal(await hue.count(), 0, "nothing to mix until someone asks for theirs");
  // Resting on one only tries it.
  const before = await bar();
  await theme("Blue").hover();
  await page.getByText("Trying: Blue", { exact: true }).waitFor();
  assert.notEqual(await bar(), before);
  await page.mouse.move(5, 5);
  await page.getByText("Trying: Blue", { exact: true }).waitFor({ state: "detached" });
  assert.equal(await bar(), before);
  assert.deepEqual(await saved(["accent", "surfaceColor"]), ["#dfaa75", "auto"]);
  await theme("Blue").click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).accent === "#55b0df");
  assert.deepEqual(await saved(["surfaceColor", "surfaceStyle", "theme", "iconSize"]), ["accent", "glass", "dark", 52], "only the colour changes");
  await page.getByRole("button", { name: "Back to the previous one", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).accent === "#dfaa75");
  await theme("Windows").click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).colorSource === "windows");
  await waitForAsyncCondition(page, () => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() === "#0078d4");
  // Your own, by eye or from the screen.
  await theme("Your own").click();
  await hue.press("ArrowRight");
  await waitForAsyncCondition(page, async () => { const cfg = await window.__TAURI__.core.invoke("get_config"); return cfg.surfaceStyle === "glass" && cfg.surfaceColor === "accent"; });
  await page.getByRole("button", { name: "Pick a colour from the screen", exact: true }).click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).accent === "#30a46c");
  assert.equal(await page.locator(".color-code").inputValue(), "#30A46C");
  // It is remembered, and it opens over any theme, one of the same colour too.
  await theme("Sea").click();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).accent === "#4f8ef7");
  assert.equal(await hue.count(), 0);
  await theme("Your own").click();
  await hue.waitFor();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).accent === "#30a46c");
  await page.evaluate(() => localStorage.setItem("booki.own-colour", "#4f8ef7"));
  await theme("Sea").click();
  await theme("Your own").click();
  await hue.waitFor();
  assert.equal(await theme("Your own").getAttribute("aria-checked"), "true", "the same colour as a theme is still yours");
  assert.deepEqual(errors, []);
  await page.close();
});

test("a theme is known again after saving, and a colour has a name", async () => {
  const { activeTheme, family, surprise, themesFor } = await import("../src/themes.js");
  for (const wallpaper of [null, { accent: "#db87a8", colours: ["#80a4ea", "#db87a8", "#b493dc"] }]) {
    const themes = themesFor(wallpaper);
    assert.equal(themes.length, 11);
    assert.equal(new Set(themes.map((theme) => theme.id)).size, 11);
    for (const theme of themes) assert.equal(activeTheme({ surfaceStyle: "glass", ...theme.patch }, themes)?.id, theme.id);
    assert.equal(activeTheme({ ...surprise(() => 0.4) }, themes), null);
  }
  assert.deepEqual(["#e5484d", "#f5a524", "#30a46c", "#0078d4", "#8e4ec6", "#d6409f", "#8a8a8a"].map(family), ["red", "orange", "green", "blue", "purple", "pink", "grey"]);
});

test("a fill with a touch of the accent stays readable, dark or light, whatever the colour", async () => {
  const { surfaceForeground } = await import("../src/surface.js");
  const { contrast, fromOklch, toOklch } = await import("../src/util-color.js");
  for (const accent of ["#0000ff", "#ffff00", "#ff0055", "#808080", "#30a46c"]) for (const theme of ["dark", "light"]) {
    const look = resolveLook({ surfaceStyle: "solid", surfaceColor: "accent", colorSource: "custom", accent, theme }, {});
    assert.equal(look.theme, theme, "the mode is still the user's");
    assert.ok(contrast(look.glassTint, surfaceForeground(look)) > 11, `${accent} ${theme} ${look.glassTint}`);
  }
  for (const hex of ["#dfaa75", "#0078d4", "#ffffff", "#000000", "#bb2649"]) { const { l, c, h } = toOklch(hex); assert.equal(fromOklch(l, c, h), hex); }
});

test("resting on a group unfolds it, and an app drops between its members", async () => {
  const group = { id: "g", kind: "group", name: "Work", path: "", args: [], children: [app("a", "Alpha"), app("b", "Beta")] };
  const { page, errors } = await openPage(browser, port, "settings.html", { cfg: makeConfig({ pinned: [group, app("c", "Gamma")] }), viewport: { width: 1200, height: 800 } });
  await page.getByRole("navigation").getByRole("button", { name: "Apps & folders", exact: true }).click();
  const row = (id) => page.locator(`.dock-list [data-pin-id="${id}"]`);
  const from = await row("c").boundingBox(), over = await row("g").boundingBox();
  await page.mouse.move(from.x + 200, from.y + 20); await page.mouse.down();
  await page.mouse.move(over.x + 200, over.y + over.height / 2, { steps: 5 });
  await row("b").waitFor();
  const beta = await row("b").boundingBox();
  await page.mouse.move(beta.x + 200, beta.y + 4, { steps: 3 }); await page.mouse.up();
  await waitForAsyncCondition(page, async () => (await window.__TAURI__.core.invoke("get_config")).pinned.length === 1);
  const rows = await page.evaluate(async () => (await window.__TAURI__.core.invoke("get_config")).pinned);
  assert.deepEqual(rows[0].children.map((p) => p.id), ["a", "c", "b"]);
  assert.deepEqual(errors, []);
  await page.close();
});
