/* Notch: what the dock leaves on the edge while it is hidden. How it looks and
   opens, what it tells you, and when it steps aside. */
import React, { useState } from "react";
import { dock as dockApi } from "../../api.js";
import { t } from "../../i18n.js";
import { overMaximized, resolveNotchMode } from "../../notch-mode.js";
import { DockScene, Icon, InfoBar, PageHeader, RadioGroup, Row, SegmentedControl, SettingsSection, Slider, Toggle, ToggleTiles, seconds } from "../ui.jsx";

const SHOWS = [["media", "music"], ["timer", "timer"], ["battery", "battery"], ["volume", "volume"], ["download", "download"], ["capture", "mic"], ["tray", "tray"]];

export function NotchPage({ cfg, set, navigate }) {
  const hides = (cfg.autoHideMode || "smart") !== "off";
  const vertical = cfg.edge === "left" || cfg.edge === "right";
  const live = cfg.notchLive || {};
  const setLive = (patch) => set({ notchLive: { ...live, ...patch } });
  const [forgot, setForgot] = useState(false);
  const stepsAside = cfg.notchVisibility !== "always";
  return <>
    <PageHeader glyph="notch" title={t("notch.section")}>{t("notchPage.hint")}</PageHeader>
    {!hides && <InfoBar severity="info" className="notch-idle" action={<button type="button" className="button" onClick={() => navigate("dock")}>{t("notchPage.toDock")}</button>}>{t("notchPage.idle")}</InfoBar>}

    <SettingsSection icon="notch" title={t("notchPage.shape")}>
      <RadioGroup label={t("beh.hidden")} value={resolveNotchMode(cfg)} onChange={(v) => set({ notchMode: v }, { flush: true, afterSave: () => dockApi.notchPreview() })}
        options={[{ value: "attached", label: t("beh.attached"), hint: t("beh.attachedHint"), art: <DockScene dock={false} notch="attached" /> },
          { value: "floating", label: t("beh.floating"), hint: t("beh.floatingHint"), art: <DockScene dock={false} notch="floating" /> },
          { value: "smart", label: t("beh.dot"), hint: t("beh.dotHint"), art: <DockScene dock={false} notch="dot" /> }]} />
      <Row label={t("beh.show")} hint={t(cfg.notchTrigger === "hover" ? "beh.hoverHint" : "beh.clickHint")}>
        <SegmentedControl value={cfg.notchTrigger || "click"} onChange={(v) => set({ notchTrigger: v })}
          options={[{ value: "click", label: t("notchPage.click") }, { value: "hover", label: t("notchPage.hover") }]} />
      </Row>
      {cfg.notchTrigger === "hover" && <Row label={t("beh.revealDelay")} hint={t("beh.revealDelayHint")}>
        <Slider value={cfg.revealDelay ?? 300} min={0} max={1000} step={50} fmt={seconds} onChange={(v) => set({ revealDelay: v })} />
      </Row>}
      {!vertical && cfg.notchTrigger !== "hover" && <Row label={t("notchPage.learn")} hint={t("notchPage.learnHint")}>
        {live.learn !== false && <button type="button" className="button" disabled={forgot} onClick={() => dockApi.notchForget().then(() => setForgot(true)).catch(() => {})}>{t(forgot ? "notchPage.forgot" : "notchPage.forget")}</button>}
        <SegmentedControl value={live.learn === false ? "off" : "on"} onChange={(value) => { setLive({ learn: value === "on" }); setForgot(false); }}
          options={[{ value: "on", label: t("notchPage.on") }, { value: "off", label: t("notchPage.off") }]} />
      </Row>}
      {!vertical && cfg.notchTrigger !== "hover" && <Toggle label={t("presence.preview")} checked={live.hoverPreview === true} onChange={(hoverPreview) => setLive({ hoverPreview })} />}
    </SettingsSection>

    <SettingsSection icon="sparkles" title={t("beh.live")} desc={t(vertical ? "beh.liveSide" : "beh.liveHint")}>
      <ToggleTiles items={[
        ...SHOWS.map(([key, glyph]) => ({ key, glyph, label: t(`beh.live${key[0].toUpperCase()}${key.slice(1)}`), hint: key === "tray" ? t("beh.liveTrayHint") : undefined, checked: live[key] !== false, onChange: (v) => setLive({ [key]: v }) })),
        { key: "agents", glyph: "agent-working", label: t("be.notchAgents"), hint: t("be.notchAgentsHint"), checked: cfg.notchAgents !== false, onChange: (v) => set({ notchAgents: v }) },
      ]} />
      {live.media !== false && <Row label={t("notch.music")} hint={t(cfg.notchMusic === "playing" ? "notch.musicPlayingHint" : "notch.musicBriefHint")}>
        <SegmentedControl value={cfg.notchMusic === "playing" ? "playing" : "brief"} onChange={(v) => set({ notchMusic: v })}
          options={[{ value: "brief", label: t("notch.musicBrief") }, { value: "playing", label: t("notch.musicPlaying") }]} />
      </Row>}
    </SettingsSection>

    <button type="button" className="ui-group ui-row ui-disclosure notch-more" onClick={() => navigate("notices")}>
      <span className="ui-row-text"><span className="ui-row-label">{t("appNotice.title")}</span><span className="ui-row-hint">{t("notchPage.notices")}</span></span><Icon name="chevron-right" className="ui-chev" />
    </button>

    <SettingsSection icon="eye" title={t("notchPage.away")}>
      <Toggle label={t("be.notchPresence")} hint={t("be.notchPresenceHint")} checked={stepsAside} onChange={(v) => set({ notchVisibility: v ? "auto" : "always" })} />
      {stepsAside && <Row label={t("presence.maximized")} hint={t(`presence.maximized.${overMaximized(live)}`)}>
        <SegmentedControl value={overMaximized(live)} options={["dim", "full", "hide"].map((value) => ({ value, label: t(`presence.maximized.${value}Short`) }))}
          onChange={(v) => setLive({ overMaximized: v })} />
      </Row>}
      {stepsAside && ["hideVideo", "predict"].map((key) => <Toggle key={key} label={t(`presence.${key}`)} checked={live[key] !== false} onChange={(v) => setLive({ [key]: v })} />)}
    </SettingsSection>
  </>;
}
