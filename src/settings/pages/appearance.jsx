/* Appearance: your own dock, over your own desktop, wears what you try. Themes
   first, then a handful of choices; what few people touch folds away below. */
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { resolveSurfaceStyle, translucent } from "../../surface.js";
import { onLookChange, surfaceColor } from "../../system-look.js";
import { activeTheme, lookNow, own, surprise, themesFor, wear } from "../../themes.js";
import { ColorPick, useSurroundings } from "../color-pick.jsx";
import { DockPreview } from "../dock-preview.jsx";
import { ThemeGallery, themeName } from "../theme-gallery.jsx";
import { CollapsibleSection, Icon, PageHeader, Row, SegmentedControl, Select, SettingsSection, Slider, Toggle } from "../ui.jsx";

/** The desktop of the dock's monitor, as a CSS background. */
function useDesktop() {
  const [desk, setDesk] = useState(null);
  useEffect(() => {
    let alive = true;
    const look = () => dockApi.desktopPicture().then((picture) => { if (alive && picture) setDesk(picture); }).catch(() => {});
    look();
    const stop = onLookChange(look);
    return () => { alive = false; stop(); };
  }, []);
  return desk;
}

const pixels = (v) => `${v}px`;
const percent = (v) => `${v}%`;

export function AppearancePage({ cfg, set }) {
  const afterSurface = { flush: true, afterSave: () => dockApi.notchPreview() };
  const paint = (patch) => set(patch, afterSurface);
  const desk = useDesktop();
  const style = resolveSurfaceStyle(cfg);
  const glass = style === "glass" && translucent(cfg);
  const fill = surfaceColor(cfg);
  const themes = themesFor(useSurroundings()?.wallpaper);
  const active = activeTheme(cfg, themes);
  const [trying, setTrying] = useState(null);
  const [before, setBefore] = useState(null);
  const keep = (patch) => { setBefore((kept) => kept || lookNow(cfg)); setTrying(null); paint(wear(patch, cfg)); };

  return <>
    <PageHeader glyph="palette" title={t("tab.appearance")}>{t("lookPage.hint")}</PageHeader>
    <div className="look-preview">
      <DockPreview cfg={trying ? { ...cfg, ...wear(trying.patch, cfg) } : cfg} stage large actual desk={desk} />
      <div className="look-preview-bar">
        <span className="look-preview-name" aria-live="polite">{trying ? t("themes.trying").replace("{name}", () => themeName(trying)) : themeName(active)}</span>
        {before && <button type="button" className="button" onClick={() => { paint(before); setBefore(null); }}><Icon name="undo" />{t("themes.back")}</button>}
        <button type="button" className="button" onClick={() => keep(surprise())}><Icon name="sparkles" />{t("themes.surprise")}</button>
      </div>
    </div>

    <SettingsSection icon="palette" title={t("themes.title")} desc={t(themes[0].desk ? "themes.hintDesk" : "themes.hint")}>
      <ThemeGallery cfg={cfg} desk={desk} themes={themes} active={active} onTry={setTrying} onPick={(theme) => keep(theme.patch)}
        onOwn={() => { if (active) keep(own(active.patch.accent && active.id !== "booki" ? active.patch.accent : "#5b8def")); }} />
      {!active && <Row label={t("themes.own")} stack><ColorPick value={cfg.accent} label={t("themes.own")} onChange={(accent) => paint({ accent })} /></Row>}
    </SettingsSection>

    <SettingsSection icon="sliders" title={t("look.fit")}>
      <Row label={t("finish.title")} hint={t(`finish.${style}Hint`)}>
        <SegmentedControl value={style} onChange={(surfaceStyle) => paint({ surfaceStyle })}
          options={["taskbar", "glass", "solid"].map((value) => ({ value, label: t(`finish.${value}`) }))} />
      </Row>
      <Row label={t("ap.theme")}>
        <SegmentedControl value={cfg.theme || "system"} onChange={(v) => set({ theme: v })}
          options={["system", "light", "dark", "auto"].map((value) => ({ value, label: t(`theme.${value}`) }))} />
      </Row>
      <Row label={t("ap.iconSize")}><Slider value={cfg.iconSize ?? 48} min={28} max={80} step={4} fmt={pixels} onChange={(v) => set({ iconSize: v })} /></Row>
      {glass && <Row label={t("dock.intensity")}><Slider value={cfg.materialStrength ?? 60} min={0} max={100} step={1} fmt={percent} onChange={(v) => paint({ materialStrength: v })} /></Row>}
      <Toggle label={t("be.magnify")} checked={cfg.magnification !== false} onChange={(v) => set({ magnification: v })} />
    </SettingsSection>

    <CollapsibleSection title={t("look.more")} hint={t("look.moreHint")}>
      {style !== "taskbar" && <Row label={t("surface.color")} hint={t("surface.colorHint")}>
        <Select label={t("surface.color")} value={fill} onChange={(value) => paint({ surfaceColor: value, surfaceTint: "" })}
          options={["auto", "accent", "wallpaper"].map((value) => ({ value, label: t(`surface.${value}`) })).concat(fill.startsWith("#") ? { value: fill, label: fill.toUpperCase() } : [])} />
      </Row>}
      {glass && <Row label={t("material.mode")} hint={t("material.hint")}>
        <Select label={t("material.mode")} value={cfg.glassEffect || "glass"} onChange={(glassEffect) => paint({ glassEffect })}
          options={[["glass", "Glass"], ["mica", "Mica"], ["acrylic", "Acrylic"], ["translucent", t("material.translucent")]].map(([value, label]) => ({ value, label }))} />
      </Row>}
      <Row label={t("ap.spacing")}><Slider value={cfg.spacing ?? 6} min={0} max={20} step={1} fmt={pixels} onChange={(v) => set({ spacing: v })} /></Row>
      <Row label={t("ap.radius")} hint={t("ap.radiusHint")}><Slider value={cfg.cornerRadius ?? 12} min={0} max={24} step={1} fmt={pixels} onChange={(v) => set({ cornerRadius: v })} /></Row>
      {cfg.magnification !== false && <>
        <Row label={t("be.zoom")} hint={t("be.zoomHint")}>
          <Slider value={Math.min(150, Math.max(110, Math.round((cfg.zoom || 1.25) * 100)))} min={110} max={150} step={5} fmt={percent} onChange={(v) => set({ zoom: v / 100 })} />
        </Row>
        <Row label={t("be.anim")}>
          <SegmentedControl value={cfg.magnifyStyle || "smooth"} onChange={(v) => set({ magnifyStyle: v })}
            options={[{ value: "spring", label: t("anim.springShort") }, { value: "smooth", label: t("anim.smoothShort") }, { value: "off", label: t("anim.offShort") }]} />
        </Row>
      </>}
      <Toggle label={t("be.showLabels")} checked={cfg.showLabels !== false} onChange={(v) => set({ showLabels: v })} />
      <Toggle label={t("be.showIndicators")} checked={cfg.showIndicators !== false} onChange={(v) => set({ showIndicators: v })} />
      {/* Retired switches: Solid covers less transparency, spacing covers
          compact, and the native material is automatic. They stay only for
          someone who changed them, so it can be undone. */}
      {!!cfg.compact && <Toggle label={t("ap.compact")} hint={t("ap.compactHint")} checked={!!cfg.compact} onChange={(v) => set({ compact: v })} />}
      {!!cfg.reduceTransparency && <Toggle label={t("overhaul.reduceTransparency")} hint={t("overhaul.reduceTransparencyHint")} checked={!!cfg.reduceTransparency} onChange={(v) => paint({ reduceTransparency: v })} />}
      {translucent(cfg) && cfg.nativeMaterial === false && <Toggle label={t("ap.nativeMaterial")} hint={t("ap.nativeMaterialHint")}
        checked={cfg.nativeMaterial !== false} onChange={(v) => paint({ nativeMaterial: v })} />}
    </CollapsibleSection>
  </>;
}
