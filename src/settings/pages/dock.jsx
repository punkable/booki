/* Dock: when it hides, what it gives way to, and where it lives. How it looks
   is the Appearance page. */
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { AppPicker } from "../app-picker.jsx";
import { baseTitle, pathKey } from "../../dock/app-candidates.js";
import { PositionPicker, positionEdges, positionSlots, slotLabel } from "../controls.jsx";
import { CollapsibleSection, DockScene, RadioGroup, PageHeader, Row, SegmentedControl, Select, SettingsSection, Slider, Toggle, seconds } from "../ui.jsx";

export function DockPage({ cfg, set }) {
  const [monitors, setMonitors] = useState([]);
  useEffect(() => { let on = true; dockApi.listMonitors().then((m) => on && setMonitors(m || [])).catch(() => {}); return () => { on = false; }; }, []);
  // The dock re-places itself when the saved config arrives; Settings only
  // flashes the notch so its new spot is visible.
  const afterPlacement = { flush: true, afterSave: () => dockApi.notchPreview() };
  const hides = (cfg.autoHideMode || "smart") !== "off";
  return <>
    <PageHeader glyph="dock" title={t("tab.dock")}>{t("dock.pageHint")}</PageHeader>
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

    <SettingsSection icon="shield" title={t("beh.exceptions")}>
      <Toggle label={t("be.hideInFullscreen")} hint={t("be.hideInFullscreenHint")} checked={cfg.hideInFullscreen !== false} onChange={(v) => set({ hideInFullscreen: v })} />
      {cfg.hideInFullscreen !== false && ["criticalPower"].map(key =>
        <Toggle key={key} label={t(`presence.${key}`)} checked={cfg.notchLive?.[key] !== false}
          onChange={value => set({ notchLive: { ...cfg.notchLive, [key]: value } })} />)}
      <AppExceptions cfg={cfg} apps={cfg.hideForApps || []} onChange={(list) => set({ hideForApps: list })} />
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

    <CollapsibleSection title={t("dock.more")} hint={t("dock.interactionHint")}>
      <Row label={t("overhaul.overflow")}>
        <SegmentedControl value={cfg.overflowMode || "adapt"} onChange={(v) => set({ overflowMode: v })}
          options={[{ value: "adapt", label: t("overhaul.adapt") }, { value: "scroll", label: t("overhaul.scroll") }]} />
      </Row>
      <Toggle label={t("be.focusRunning")} hint={t("be.focusRunningHint")} checked={cfg.focusIfRunning !== false} onChange={(v) => set({ focusIfRunning: v })} />
      <Toggle label={t("be.alwaysOnTop")} hint={t("be.alwaysOnTopHint")} checked={cfg.alwaysOnTop !== false} onChange={(v) => set({ alwaysOnTop: v })} />
      <Toggle label={t("be.taskbarFollow")} hint={t("be.taskbarFollowHint")} checked={cfg.taskbarFollow !== false} onChange={(v) => set({ taskbarFollow: v })} />
      {cfg.taskbarFollow !== false && (cfg.taskbarSettleMs ?? 1000) !== 1000 && <Row label={t("be.taskbarSettle")} hint={t("be.taskbarSettleHint")}>
        <Slider value={cfg.taskbarSettleMs ?? 1000} min={0} max={3000} step={100} fmt={(v) => (v === 0 ? t("be.taskbarSettleOff") : seconds(v))} onChange={(v) => set({ taskbarSettleMs: v })} />
      </Row>}
      {cfg.taskbarFollow !== false && cfg.taskbarHoldWhileHover === false && <Toggle label={t("be.taskbarHoldHover")} hint={t("be.taskbarHoldHoverHint")} checked={false} onChange={(v) => set({ taskbarHoldWhileHover: v })} />}
    </CollapsibleSection>
  </>;
}

const flatPins = (items = []) => items.flatMap((item) => (item.kind === "group" ? flatPins(item.children) : item.kind === "app" ? [item] : []));
const exeOf = (path) => String(path || "").split(/[\\/]/).pop().toLowerCase();
const titled = (name) => name.charAt(0).toUpperCase() + name.slice(1);

/** Programs that keep the dock tucked away while they are in front. Picked
 *  from the windows open now, stored as their file name ("code.exe") and shown
 *  by the name and icon people know them by. */
function AppExceptions({ cfg, apps, onChange }) {
  const [windows, setWindows] = useState([]);
  useEffect(() => {
    const look = () => dockApi.listWindows().then((list) => setWindows(list || [])).catch(() => {});
    void look();
    // Someone goes and opens the app they are missing here.
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);
  const pins = flatPins(cfg.pinned);
  const describe = (exe) => {
    const open = windows.find((w) => exeOf(w.exe) === exe);
    const pin = pins.find((item) => exeOf(item.path) === exe || (open && pathKey(item.path) === pathKey(open.exe)));
    return { id: exe, name: pin?.name || open?.app || titled(baseTitle(exe)), path: open?.exe || pin?.path || "" };
  };
  const options = [...new Set(windows.map((w) => exeOf(w.exe)).filter(Boolean))].map(describe);
  return <Row label={t("beh.apps")} hint={t("beh.appsHint")} stack>
    <AppPicker label={t("beh.apps")} chosen={apps.map(describe)} options={options} empty={t("beh.noApps")}
      onAdd={(added) => onChange([...apps, ...added.map((app) => app.id)])} onRemove={(app) => onChange(apps.filter((exe) => exe !== app.id))} />
  </Row>;
}
