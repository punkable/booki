/* Appearance: your own dock, over your own desktop, wears what you try. Then
   four choices, each in one place: its colour, what it is made of, its shape
   and how it moves. */
import React, { useEffect, useRef, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { resolveSurfaceStyle, transparencyReduced } from "../../surface.js";
import { paintedLook, surfaceColor } from "../../system-look.js";
import { activeTheme, lookNow, own, surprise, themesFor } from "../../themes.js";
import { ColorPick, useSurroundings } from "../color-pick.jsx";
import { DockPreview } from "../dock-preview.jsx";
import { MaterialPicker } from "../material-picker.jsx";
import { ThemeGallery, themeName } from "../theme-gallery.jsx";
import { Icon, PageHeader, Row, SegmentedControl, SettingsSection, Slider, Toggle } from "../ui.jsx";

const pixels = (v) => `${v}px`;
const percent = (v) => `${v}%`;

/** The last colour of your own, to find it again after trying a theme. */
const MINE = "booki.own-colour";
const remembered = () => { try { return localStorage.getItem(MINE) || ""; } catch { return ""; } };
const remember = (accent) => { try { localStorage.setItem(MINE, accent); } catch { /* it is only a comfort */ } };

export function AppearancePage({ cfg, set }) {
  const afterSurface = { flush: true, afterSave: () => dockApi.notchPreview() };
  const paint = (patch) => set(patch, afterSurface);
  const seen = useSurroundings();
  const style = resolveSurfaceStyle(cfg);
  const fill = surfaceColor(cfg);
  const themes = themesFor(seen?.wallpaper);
  // "Yours" is a place of its own: a colour can be the same as a theme's.
  const [making, setMaking] = useState(false);
  const worn = activeTheme(cfg, themes);
  const active = making ? null : worn;
  const [trying, setTrying] = useState(null);
  const [before, setBefore] = useState(null);
  const picker = useRef(null);
  const keep = (patch) => { setBefore((kept) => kept || lookNow(cfg)); setTrying(null); paint(patch); };
  const makeOwn = () => {
    if (!active) return;
    setMaking(true);
    keep(own(remembered() || paintedLook(cfg).accent));
  };
  const change = (accent) => { remember(accent); paint(own(accent)); };
  useEffect(() => { if (making) picker.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }); }, [making]);
  useEffect(() => { if (!worn) remember(String(cfg.accent || "")); }, [worn, cfg.accent]);
  const shown = trying ? { ...cfg, ...trying.patch } : cfg;
  const name = trying ? t("themes.trying").replace("{name}", () => trying.name) : `${themeName(active)} · ${t(`finish.${style}`)}`;
  const oldWindows = style === "mica" && seen?.build > 0 && seen.build < 22000;

  return <>
    <PageHeader glyph="palette" title={t("tab.appearance")}>{t("lookPage.hint")}</PageHeader>
    <div className="look-preview">
      <DockPreview cfg={shown} stage large actual behind />
      <div className="look-preview-bar">
        <span className="look-preview-name" aria-live="polite">{name}</span>
        {before && <button type="button" className="button" onClick={() => { setMaking(false); paint(before); setBefore(null); }}><Icon name="undo" />{t("themes.back")}</button>}
        <button type="button" className="button" onClick={() => { setMaking(true); keep(surprise()); }}><Icon name="sparkles" />{t("themes.surprise")}</button>
      </div>
    </div>

    <SettingsSection icon="palette" title={t("themes.title")} desc={t(themes[0].desk ? "themes.hintDesk" : "themes.hint")}>
      <ThemeGallery cfg={cfg} themes={themes} active={active} mine={active ? remembered() : cfg.accent}
        onTry={(theme) => setTrying(theme && { patch: theme.patch, name: themeName(theme) })}
        onPick={(theme) => { setMaking(false); keep(theme.patch); }} onOwn={makeOwn} />
      {!active && <div ref={picker}><Row label={t("themes.own")} hint={t("themes.ownHint")} stack><ColorPick value={cfg.accent} label={t("themes.own")} onChange={change} /></Row></div>}
    </SettingsSection>

    <SettingsSection icon="material" title={t("finish.title")} desc={t("finish.desc")}>
      <MaterialPicker cfg={cfg} value={style} onPick={(surfaceStyle) => { setTrying(null); paint({ surfaceStyle }); }}
        onTry={(surfaceStyle) => setTrying(surfaceStyle && { patch: { surfaceStyle }, name: t(`finish.${surfaceStyle}`) })} />
      {oldWindows && <p className="inline-note">{t("finish.micaOld")}</p>}
      {transparencyReduced(cfg) && style !== "solid" && <p className="inline-note">{t("finish.reduced")}</p>}
      {["glass", "acrylic", "clear"].includes(style) && <Row label={t("dock.intensity")} hint={t("finish.densityHint")}><Slider value={cfg.materialStrength ?? 60} min={0} max={100} step={1} fmt={percent} onChange={(v) => paint({ materialStrength: v })} /></Row>}
      {style !== "none" && <Row label={t("surface.color")}>
        <SegmentedControl value={fill} onChange={(value) => paint({ surfaceColor: value, surfaceTint: "" })}
          options={["auto", "accent", "wallpaper"].map((value) => ({ value, label: t(`surface.${value}`) })).concat(fill.startsWith("#") ? { value: fill, label: fill.toUpperCase() } : [])} />
      </Row>}
      <Row label={t("ap.theme")}>
        <SegmentedControl value={cfg.theme || "system"} onChange={(v) => set({ theme: v })}
          options={["system", "light", "dark", "auto"].map((value) => ({ value, label: t(`theme.${value}`) }))} />
      </Row>
    </SettingsSection>

    <SettingsSection icon="grid" title={t("look.shape")}>
      <Row label={t("ap.iconSize")}><Slider value={cfg.iconSize ?? 48} min={28} max={80} step={4} fmt={pixels} onChange={(v) => set({ iconSize: v })} /></Row>
      <Row label={t("ap.spacing")}><Slider value={cfg.spacing ?? 6} min={0} max={20} step={1} fmt={pixels} onChange={(v) => set({ spacing: v })} /></Row>
      <Row label={t("ap.radius")}><Slider value={cfg.cornerRadius ?? 12} min={0} max={24} step={1} fmt={pixels} onChange={(v) => set({ cornerRadius: v })} /></Row>
    </SettingsSection>

    <SettingsSection icon="sliders" title={t("look.moves")}>
      <Toggle label={t("be.magnify")} checked={cfg.magnification !== false} onChange={(v) => set({ magnification: v })} />
      {cfg.magnification !== false && <>
        <Row label={t("be.zoom")}>
          <Slider value={Math.min(150, Math.max(110, Math.round((cfg.zoom || 1.25) * 100)))} min={110} max={150} step={5} fmt={percent} onChange={(v) => set({ zoom: v / 100 })} />
        </Row>
        <Row label={t("be.anim")}>
          <SegmentedControl value={cfg.magnifyStyle || "smooth"} onChange={(v) => set({ magnifyStyle: v })}
            options={[{ value: "spring", label: t("anim.springShort") }, { value: "smooth", label: t("anim.smoothShort") }, { value: "off", label: t("anim.offShort") }]} />
        </Row>
      </>}
      <Toggle label={t("be.showLabels")} checked={cfg.showLabels !== false} onChange={(v) => set({ showLabels: v })} />
      <Toggle label={t("be.showIndicators")} checked={cfg.showIndicators !== false} onChange={(v) => set({ showIndicators: v })} />
      {/* Retired switches: they stay only for someone who changed them, so it
          can be undone. */}
      {!!cfg.compact && <Toggle label={t("ap.compact")} hint={t("ap.compactHint")} checked={!!cfg.compact} onChange={(v) => set({ compact: v })} />}
      {!!cfg.reduceTransparency && <Toggle label={t("overhaul.reduceTransparency")} hint={t("overhaul.reduceTransparencyHint")} checked={!!cfg.reduceTransparency} onChange={(v) => paint({ reduceTransparency: v })} />}
      {["glass", "acrylic"].includes(style) && cfg.nativeMaterial === false && <Toggle label={t("ap.nativeMaterial")} hint={t("ap.nativeMaterialHint")}
        checked={cfg.nativeMaterial !== false} onChange={(v) => paint({ nativeMaterial: v })} />}
    </SettingsSection>
  </>;
}
