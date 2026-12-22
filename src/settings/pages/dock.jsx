/* Dock: how it behaves, where it lives, how it looks, how it reacts.
   One page, ordered by how often people change each thing. */
import { DOCK_PRESETS } from "../../dock/presets.js";
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { overMaximized, resolveNotchMode } from "../../notch-mode.js";
import { resolveSurfaceStyle, translucent } from "../../surface.js";
import { colorSource, surfaceColor } from "../../system-look.js";
import { DockPreview } from "../dock-preview.jsx";
import { AppNotices } from "../app-notices.jsx";
import { FinishPicker } from "../finish-picker.jsx";
import { AccentPicker, ColorSourcePicker, PositionPicker, SurfaceColorPicker, positionEdges, positionSlots, slotLabel } from "../controls.jsx";
import { CollapsibleSection, DockScene, RadioGroup, PageHeader, Row, SegmentedControl, Select, SettingsSection, Slider, Toggle } from "../ui.jsx";

const seconds = (ms) => `${(ms / 1000).toFixed(ms % 1000 === 0 ? 0 : ms % 100 === 0 ? 1 : 2)} s`;

export function DockPage({ cfg, set }) {
  const [monitors, setMonitors] = useState([]);
  useEffect(() => { let on = true; dockApi.listMonitors().then((m) => on && setMonitors(m || [])).catch(() => {}); return () => { on = false; }; }, []);
  // The dock re-places itself when the saved config arrives; Settings only
  // flashes the notch so its new spot is visible.
  const afterPlacement = { flush: true, afterSave: () => dockApi.notchPreview() };
  const afterSurface = { flush: true, afterSave: () => dockApi.notchPreview() };
  const hides = (cfg.autoHideMode || "smart") !== "off";
  const vertical = cfg.edge === "left" || cfg.edge === "right";
  const style = resolveSurfaceStyle(cfg);
  const seeThrough = translucent(cfg);
  const [strength, setStrength] = useState(null);
  const [effect, setEffect] = useState(null);
  const resetFinish = () => { setStrength(null); setEffect(null); };
  useEffect(resetFinish, [style, seeThrough, cfg.materialStrength, cfg.glassEffect]);
  const preview = { ...cfg, materialStrength: strength ?? cfg.materialStrength ?? 60, glassEffect: effect ?? (cfg.glassEffect || "glass") };

  return <>
    <PageHeader title={t("tab.dock")}>{t("dock.pageHint")}</PageHeader>
    <div className="sticky-preview"><DockPreview cfg={preview} stage /></div>


    {/* What most people change, in the order they reach for it. Everything
        else is one disclosure away, so the page reads at a glance. */}
    {/* Behaviour answers three separate questions (when it hides, how it comes
        back, what stays while hidden) instead of mixing them into modes. */}
    <SettingsSection icon="eye" title={t("dock.behavior")}>
      <RadioGroup label={t("beh.hide")} value={cfg.autoHideMode || "smart"} onChange={(v) => set({ autoHideMode: v })}
        options={[{ value: "off", label: t("beh.never"), hint: t("beh.neverHint"), art: <DockScene windowed /> },
          { value: "smart", label: t("beh.covered"), hint: t("beh.coveredHint"), art: <DockScene windowed dock={false} notch="attached" /> },
          { value: "edge", label: t("beh.idle"), hint: t("beh.idleHint"), art: <DockScene dock={false} notch="attached" /> }]} />
      {hides && <Row label={t("be.hideDelay")} hint={t("be.hideDelayHint")}>
        <Slider value={cfg.autoHideDelay ?? 650} min={0} max={2500} step={50} fmt={seconds} onChange={(v) => set({ autoHideDelay: v })} />
      </Row>}
    </SettingsSection>

    {/* The notch is where a hidden dock lives: how it looks, how it opens
        and what it tells you, in one place. */}
    {hides && <SettingsSection icon="sparkles" title={t("notch.section")}>
      <RadioGroup label={t("beh.hidden")} value={resolveNotchMode(cfg)} onChange={(v) => set({ notchMode: v }, afterPlacement)}
        options={[{ value: "attached", label: t("beh.attached"), hint: t("beh.attachedHint"), art: <DockScene dock={false} notch="attached" /> },
          { value: "floating", label: t("beh.floating"), hint: t("beh.floatingHint"), art: <DockScene dock={false} notch="floating" /> },
          { value: "smart", label: t("beh.dot"), hint: t("beh.dotHint"), art: <DockScene dock={false} notch="dot" /> }]} />
      <RadioGroup label={t("beh.show")} value={cfg.notchTrigger || "click"} onChange={(v) => set({ notchTrigger: v })}
        options={[{ value: "click", label: t("beh.click"), hint: t("beh.clickHint"), art: <DockScene dock={false} notch="attached" cursor="click" /> },
          { value: "hover", label: t("beh.hover"), hint: t("beh.hoverHint"), art: <DockScene dock={false} notch="attached" cursor="hover" /> }]} />
      {cfg.notchTrigger === "hover" && <Row label={t("beh.revealDelay")} hint={t("beh.revealDelayHint")}>
        <Slider value={cfg.revealDelay ?? 300} min={0} max={1000} step={50} fmt={seconds} onChange={(v) => set({ revealDelay: v })} />
      </Row>}
      {!vertical && cfg.notchTrigger !== "hover" && <Toggle label={t("presence.preview")}
        checked={cfg.notchLive?.hoverPreview === true}
        onChange={(hoverPreview) => set({ notchLive: { ...cfg.notchLive, hoverPreview } })} />}
      <Row label={t("beh.live")} hint={vertical ? t("beh.liveSide") : t("beh.liveHint")} stack>
        <div className="live-toggles">
          {["media", "timer", "battery", "volume", "download", "capture", "tray"].map((key) => <React.Fragment key={key}>
            <Toggle label={t(`beh.live${key[0].toUpperCase()}${key.slice(1)}`)} hint={key === "tray" ? t("beh.liveTrayHint") : undefined}
              checked={(cfg.notchLive || {})[key] !== false} onChange={(v) => set({ notchLive: { ...(cfg.notchLive || {}), [key]: v } })} />
            {key === "media" && (cfg.notchLive || {}).media !== false && <Row label={t("notch.music")} hint={t(cfg.notchMusic === "playing" ? "notch.musicPlayingHint" : "notch.musicBriefHint")}>
              <SegmentedControl value={cfg.notchMusic === "playing" ? "playing" : "brief"} onChange={(v) => set({ notchMusic: v })}
                options={[{ value: "brief", label: t("notch.musicBrief") }, { value: "playing", label: t("notch.musicPlaying") }]} />
            </Row>}
          </React.Fragment>)}
          <Toggle label={t("be.notchAgents")} hint={t("be.notchAgentsHint")} checked={cfg.notchAgents !== false} onChange={(v) => set({ notchAgents: v })} />
        </div>
      </Row>
      <Toggle label={t("be.notchPresence")} hint={t("be.notchPresenceHint")} checked={cfg.notchVisibility !== "always"}
        onChange={(v) => set({ notchVisibility: v ? "auto" : "always" })} />
      {cfg.notchVisibility !== "always" && <Row label={t("presence.maximized")} hint={t(`presence.maximized.${overMaximized(cfg.notchLive)}`)}>
        <SegmentedControl value={overMaximized(cfg.notchLive)}
          options={["dim", "full", "hide"].map((value) => ({ value, label: t(`presence.maximized.${value}Short`) }))}
          onChange={(v) => set({ notchLive: { ...cfg.notchLive, overMaximized: v } })} />
      </Row>}
      {cfg.notchVisibility !== "always" && ["hideVideo", "predict"].map((key) =>
        <Toggle key={key} label={t(`presence.${key}`)} checked={cfg.notchLive?.[key] !== false}
          onChange={(v) => set({ notchLive: { ...cfg.notchLive, [key]: v } })} />)}
    </SettingsSection>}

    <AppNotices cfg={cfg} set={set} />

    <SettingsSection icon="shield" title={t("beh.exceptions")}>
      <Toggle label={t("be.hideInFullscreen")} hint={t("be.hideInFullscreenHint")} checked={cfg.hideInFullscreen !== false} onChange={(v) => set({ hideInFullscreen: v })} />
      {cfg.hideInFullscreen !== false && ["criticalPower", ...(cfg.notchAgents !== false ? ["urgentAgents"] : [])].map(key =>
        <Toggle key={key} label={t(`presence.${key}`)} checked={cfg.notchLive?.[key] !== false}
          onChange={value => set({ notchLive: { ...cfg.notchLive, [key]: value } })} />)}
      <AppExceptions apps={cfg.hideForApps || []} onChange={(list) => set({ hideForApps: list })} />
    </SettingsSection>

    <SettingsSection icon="app" title={t("be.position")}>
      <div className="row-block"><PositionPicker cfg={cfg} set={set} afterPlacement={afterPlacement} monitors={monitors} /></div>
      <Row label={t("be.edgeLabel")}>
        <SegmentedControl value={cfg.edge || "bottom"} onChange={(v) => set({ edge: v }, afterPlacement)}
          options={positionEdges.map((value) => ({ value, label: t(`edge.${value}`) }))} />
      </Row>
      <Row label={t("be.alignLabel")}>
        <SegmentedControl value={cfg.notchPosition || "center"} onChange={(v) => set({ notchPosition: v }, afterPlacement)}
          options={positionSlots.map((value) => ({ value, label: slotLabel(value) }))} />
      </Row>
      <Row label={t("be.edgeGap")} hint={t("be.edgeGapHint")}>
        <Slider value={cfg.edgeGap ?? 12} min={0} max={72} step={2} fmt={(v) => (v === 0 ? t("be.edgeGapFlush") : `${v}px`)} onChange={(v) => set({ edgeGap: v }, afterPlacement)} />
      </Row>
      {monitors.length > 1 && <Row label={t("be.monitor")} hint={cfg.monitor === -2 ? t("mon.followHint") : undefined}>
        <Select label={t("be.monitor")} value={String(cfg.monitor ?? -1)}
          options={[{ value: "-1", label: t("mon.auto") }, { value: "-2", label: t("mon.follow") }, ...monitors.map((m) => ({ value: String(m.index), label: `${t("be.monitor")} ${m.index + 1} · ${m.w}×${m.h}${m.primary ? ` · ${t("mon.primary")}` : ""}` }))]}
          onChange={(v) => { const n = Number(v); set({ monitor: n, monitorName: n < 0 ? "" : monitors.find((m) => m.index === n)?.name || "" }, afterPlacement); }} />
      </Row>}
    </SettingsSection>

    <SettingsSection icon="palette" title={t("tab.appearance")}>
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
    </SettingsSection>

    <SettingsSection icon="sliders" title={t("gp.size")}>
      <Row label={t("ap.iconSize")}><Slider value={cfg.iconSize ?? 48} min={28} max={80} step={4} fmt={(v) => `${v}px`} onChange={(v) => set({ iconSize: v })} /></Row>
    </SettingsSection>

    <CollapsibleSection title={t("dock.more")} hint={t("dock.interactionHint")}>
      {/* Retired switches: Solid covers less transparency, spacing covers
          compact, and the native material is automatic. They stay only for
          someone who changed them, so it can be undone. */}
      {!!cfg.reduceTransparency && <Toggle label={t("overhaul.reduceTransparency")} hint={t("overhaul.reduceTransparencyHint")} checked={!!cfg.reduceTransparency} onChange={(v) => set({ reduceTransparency: v }, afterSurface)} />}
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
      <Row label={t("overhaul.overflow")}>
        <SegmentedControl value={cfg.overflowMode || "adapt"} onChange={(v) => set({ overflowMode: v })}
          options={[{ value: "adapt", label: t("overhaul.adapt") }, { value: "scroll", label: t("overhaul.scroll") }]} />
      </Row>
      <Toggle label={t("be.showLabels")} checked={cfg.showLabels !== false} onChange={(v) => set({ showLabels: v })} />
      <Toggle label={t("be.showIndicators")} checked={cfg.showIndicators !== false} onChange={(v) => set({ showIndicators: v })} />
      <Toggle label={t("be.focusRunning")} hint={t("be.focusRunningHint")} checked={cfg.focusIfRunning !== false} onChange={(v) => set({ focusIfRunning: v })} />
      <Toggle label={t("be.alwaysOnTop")} hint={t("be.alwaysOnTopHint")} checked={cfg.alwaysOnTop !== false}
        onChange={(v) => { set({ alwaysOnTop: v }); dockApi.setAlwaysOnTop(v); }} />
      <Toggle label={t("be.taskbarFollow")} hint={t("be.taskbarFollowHint")} checked={cfg.taskbarFollow !== false} onChange={(v) => set({ taskbarFollow: v })} />
      {cfg.taskbarFollow !== false && (cfg.taskbarSettleMs ?? 1000) !== 1000 && <Row label={t("be.taskbarSettle")} hint={t("be.taskbarSettleHint")}>
        <Slider value={cfg.taskbarSettleMs ?? 1000} min={0} max={3000} step={100} fmt={(v) => (v === 0 ? t("be.taskbarSettleOff") : seconds(v))} onChange={(v) => set({ taskbarSettleMs: v })} />
      </Row>}
      {cfg.taskbarFollow !== false && cfg.taskbarHoldWhileHover === false && <Toggle label={t("be.taskbarHoldHover")} hint={t("be.taskbarHoldHoverHint")} checked={false} onChange={(v) => set({ taskbarHoldWhileHover: v })} />}
      {seeThrough && cfg.nativeMaterial === false && <Toggle label={t("ap.nativeMaterial")} hint={t("ap.nativeMaterialHint")}
        checked={cfg.nativeMaterial !== false} onChange={(v) => set({ nativeMaterial: v }, afterSurface)} />}
    </CollapsibleSection>
  </>;
}

/** Programs that keep the dock tucked away while they are in front. Picked
 *  from the windows open now, stored as their file name ("code.exe"). */
function AppExceptions({ apps, onChange }) {
  const [open, setOpen] = useState([]);
  const refresh = () => dockApi.listWindows().then((list) => {
    const names = new Map();
    for (const w of list || []) {
      const exe = (w.exe || "").split(/[\\/]/).pop().toLowerCase();
      if (exe && !apps.includes(exe) && !names.has(exe)) names.set(exe, w.title || exe);
    }
    setOpen([...names].map(([value, title]) => ({ value, label: `${title} · ${value}` })));
  }).catch(() => {});
  useEffect(() => { refresh(); }, [apps.join("|")]); // eslint-disable-line react-hooks/exhaustive-deps
  return <Row label={t("beh.apps")} hint={t("beh.appsHint")} stack>
    <div className="app-exceptions">
      {apps.length ? apps.map((exe) => <span className="app-exception" key={exe}>{exe}
        <button type="button" aria-label={`${t("beh.removeApp")} ${exe}`} title={t("beh.removeApp")} onClick={() => onChange(apps.filter((a) => a !== exe))}>×</button>
      </span>) : <span className="ui-row-hint">{t("beh.noApps")}</span>}
    </div>
    {open.length > 0 && <Select label={t("beh.addApp")} value="" options={[{ value: "", label: t("beh.addApp") }, ...open]}
      onChange={(v) => v && onChange([...apps, v])} />}
  </Row>;
}
