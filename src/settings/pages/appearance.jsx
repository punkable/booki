/* Appearance: the dock's material, colours and size, with the dock itself on
   top so every change is seen as it is made. */
import React, { useEffect, useState } from "react";
import { DOCK_PRESETS } from "../../dock/presets.js";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { resolveSurfaceStyle, translucent } from "../../surface.js";
import { colorSource, surfaceColor } from "../../system-look.js";
import { DockPreview } from "../dock-preview.jsx";
import { FinishPicker } from "../finish-picker.jsx";
import { AccentPicker, ColorSourcePicker, SurfaceColorPicker } from "../controls.jsx";
import { PageHeader, Row, SegmentedControl, Select, SettingsSection, Slider, Toggle } from "../ui.jsx";

export function AppearancePage({ cfg, set }) {
  const afterSurface = { flush: true, afterSave: () => dockApi.notchPreview() };
  const style = resolveSurfaceStyle(cfg);
  const seeThrough = translucent(cfg);
  const [strength, setStrength] = useState(null);
  const [effect, setEffect] = useState(null);
  const resetFinish = () => { setStrength(null); setEffect(null); };
  useEffect(resetFinish, [style, seeThrough, cfg.materialStrength, cfg.glassEffect]);
  const preview = { ...cfg, materialStrength: strength ?? cfg.materialStrength ?? 60, glassEffect: effect ?? (cfg.glassEffect || "glass") };

  return <>
    <PageHeader glyph="palette" title={t("tab.appearance")}>{t("lookPage.hint")}</PageHeader>
    <div className="sticky-preview"><DockPreview cfg={preview} stage /></div>

    <SettingsSection icon="palette" title={t("lookPage.style")}>
      <Row label={t("ap.theme")}>
        <SegmentedControl value={cfg.theme || "system"} onChange={(v) => set({ theme: v })}
          options={["system", "light", "dark", "auto"].map((value) => ({ value, label: t(`theme.${value}`) }))} />
      </Row>
      <Row label={t("finish.title")} stack><FinishPicker cfg={cfg} set={(patch) => set(patch, afterSurface)} /></Row>
      {style === "glass" && seeThrough && <Row label={t("dock.intensity")} hint={t("material.hint")}>
        <div className="strength-preview">
          <Select label={t("material.mode")} value={preview.glassEffect} onChange={setEffect}
            options={["glass", "mica", "acrylic", "translucent"].map(value => ({ value, label: { glass: "Glass", mica: "Mica", acrylic: "Acrylic", translucent: t("material.translucent") }[value] }))} />
          <Slider value={strength ?? cfg.materialStrength ?? 60} min={0} max={100} step={1} fmt={(v) => `${v}%`} onChange={setStrength} />
          {(preview.materialStrength !== (cfg.materialStrength ?? 60) || preview.glassEffect !== (cfg.glassEffect || "glass")) && <div className="preset-buttons">
            <button type="button" className="button" onClick={resetFinish}>{t("clip.cancel")}</button>
            <button type="button" className="button button-accent" onClick={() => {
              set({ materialStrength: preview.materialStrength, glassEffect: preview.glassEffect }, afterSurface);
              resetFinish();
            }}>{t("prof.apply")}</button>
          </div>}
        </div>
      </Row>}
      {/* Presets are shortcuts to a whole look, beside the style they set. */}
      <Row label={t("refine.presets")} hint={t("refine.presetsHint")}>
        <div className="preset-buttons">{DOCK_PRESETS.map((preset) => <button key={preset.id} type="button" className="button" title={t(`refine.${preset.id}Hint`)}
          aria-label={`${t("refine.applyPreset")} ${t(`refine.${preset.id}`)}`} onClick={() => set(preset.patch, afterSurface)}>{t(`refine.${preset.id}`)}</button>)}</div>
      </Row>
      {style === "taskbar"
        ? <div className="row-block"><p className="swatch-caption look-now"><span className="look-now-dot" aria-hidden="true" />{t("surface.taskbarNote")}</p></div>
        : <Row label={t("surface.color")} hint={t("surface.colorHint")} stack><SurfaceColorPicker value={surfaceColor(cfg)} onChange={(v) => set({ surfaceColor: v, surfaceTint: "" }, afterSurface)} /></Row>}
      <Row label={t("look.source")} hint={t("look.sourceHint")} stack>
        <ColorSourcePicker cfg={cfg} set={set}>
          {colorSource(cfg) === "custom" && <AccentPicker value={cfg.accent} onChange={(v) => set({ accent: v })} />}
        </ColorSourcePicker>
      </Row>
      {/* Retired switches: Solid covers less transparency, spacing covers
          compact, and the native material is automatic. They stay only for
          someone who changed them, so it can be undone. */}
      {!!cfg.reduceTransparency && <Toggle label={t("overhaul.reduceTransparency")} hint={t("overhaul.reduceTransparencyHint")} checked={!!cfg.reduceTransparency} onChange={(v) => set({ reduceTransparency: v }, afterSurface)} />}
      {seeThrough && cfg.nativeMaterial === false && <Toggle label={t("ap.nativeMaterial")} hint={t("ap.nativeMaterialHint")}
        checked={cfg.nativeMaterial !== false} onChange={(v) => set({ nativeMaterial: v }, afterSurface)} />}
    </SettingsSection>

    <SettingsSection icon="sliders" title={t("gp.size")}>
      <Row label={t("ap.iconSize")}><Slider value={cfg.iconSize ?? 48} min={28} max={80} step={4} fmt={(v) => `${v}px`} onChange={(v) => set({ iconSize: v })} /></Row>
      <Row label={t("ap.spacing")}><Slider value={cfg.spacing ?? 6} min={0} max={20} step={1} fmt={(v) => `${v}px`} onChange={(v) => set({ spacing: v })} /></Row>
      <Row label={t("ap.radius")} hint={t("ap.radiusHint")}><Slider value={cfg.cornerRadius ?? 12} min={0} max={24} step={1} fmt={(v) => `${v}px`} onChange={(v) => set({ cornerRadius: v })} /></Row>
      {!!cfg.compact && <Toggle label={t("ap.compact")} hint={t("ap.compactHint")} checked={!!cfg.compact} onChange={(v) => set({ compact: v })} />}
      <Toggle label={t("be.magnify")} checked={cfg.magnification !== false} onChange={(v) => set({ magnification: v })} />
      {cfg.magnification !== false && <>
        <Row label={t("be.zoom")} hint={t("be.zoomHint")}>
          <Slider value={Math.min(150, Math.max(110, Math.round((cfg.zoom || 1.25) * 100)))} min={110} max={150} step={5} fmt={(v) => `${v}%`} onChange={(v) => set({ zoom: v / 100 })} />
        </Row>
        <Row label={t("be.anim")}>
          <SegmentedControl value={cfg.magnifyStyle || "smooth"} onChange={(v) => set({ magnifyStyle: v })}
            options={[{ value: "spring", label: t("anim.springShort") }, { value: "smooth", label: t("anim.smoothShort") }, { value: "off", label: t("anim.offShort") }]} />
        </Row>
      </>}
      <Toggle label={t("be.showLabels")} checked={cfg.showLabels !== false} onChange={(v) => set({ showLabels: v })} />
      <Toggle label={t("be.showIndicators")} checked={cfg.showIndicators !== false} onChange={(v) => set({ showIndicators: v })} />
    </SettingsSection>
  </>;
}
