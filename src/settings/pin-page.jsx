/* What can be changed of one pin: an app, a folder, a site or a group. */
import React, { useEffect, useRef, useState } from "react";
import { dock, pickAppFile, pickFolder } from "../api.js";
import { t } from "../i18n.js";
import { PreviewPin } from "./dock-preview.jsx";
import { GroupLook } from "./group-look.jsx";
import { PinHotkey } from "./controls.jsx";
import { Menu } from "./menu.jsx";
import { kindLabel, pinLabel } from "./pin-names.js";
import { Icon, Row } from "./ui.jsx";

export function PinPage({ item, missing, menu, onChange, onPickIcon, onError }) {
  const isFile = ["app", "folder"].includes(item.kind);
  const tried = async (work) => { try { await work(); } catch { onError(t("overhaul.failed")); } };
  return <div className="card pin-page">
    <header className="pin-page-head">
      <PreviewPin item={item} size={48} gap={6} />
      <div><h2>{pinLabel(item)}</h2><p>{kindLabel(item)}</p></div>
      <Menu label={t("library.more")} icon="more" iconOnly items={menu} />
    </header>
    {item.kind !== "separator" && <Row label={t("apps.rename")}><input className="text-field" aria-label={t("apps.rename")} value={item.name || ""} onChange={(event) => onChange({ name: event.target.value }, true)} /></Row>}
    {(isFile || item.kind === "action") && <Row label={t("library.icon")}><button type="button" className="button" onClick={onPickIcon}><Icon name="palette" />{t("apps.changeIcon")}</button></Row>}
    {isFile && <PinHotkey pin={item} onChange={(hotkey) => onChange({ hotkey })} />}
    {isFile && item.path && <Row label={t("library.location")} hint={<>
      <span className="pin-path">{item.path}</span>
      {missing && <span className="pin-missing" role="status"><Icon name="alert" />{t("apps.missing")}</span>}</>}>
      <button type="button" className="button" onClick={() => tried(() => dock.openLocation(item.path))}>{t("apps.openLoc")}</button>
      <button type="button" className="button" onClick={() => tried(async () => {
        const path = await (item.kind === "folder" ? pickFolder() : pickAppFile());
        if (path) onChange({ path, icon: null });
      })}>{t("apps.reassign")}</button>
    </Row>}
  </div>;
}

/** A group's page starts like a folder in Windows 11: its icon (click it for
 *  colour and symbol), its name edited in place, and its actions. */
export function GroupHead({ item, menu, onChange, onPickIcon, onAdd, naming = false }) {
  const [looking, setLooking] = useState(false);
  const ref = useRef(null);
  useEffect(() => {
    if (!looking) return undefined;
    const away = (event) => { if (!ref.current?.contains(event.target)) setLooking(false); };
    const key = (event) => { if (event.key === "Escape") { event.stopPropagation(); setLooking(false); ref.current?.querySelector(".group-hero-icon")?.focus(); } };
    document.addEventListener("pointerdown", away); document.addEventListener("keydown", key, true);
    return () => { document.removeEventListener("pointerdown", away); document.removeEventListener("keydown", key, true); };
  }, [looking]);
  return <header className="group-hero" ref={ref}>
    <button type="button" className="group-hero-icon" aria-haspopup="dialog" aria-expanded={looking} aria-label={t("library.appearance")} title={t("library.appearance")} onClick={() => setLooking(!looking)}>
      <PreviewPin item={item} size={72} gap={8} />
      <span className="group-hero-edit" aria-hidden="true"><Icon name="pencil" /></span>
    </button>
    {looking && <div className="group-hero-look" role="dialog" aria-label={t("library.appearance")}>
      <GroupLook key={item.id} item={item} onChange={(style) => onChange({ style })} />
      {!item.style?.glyph && <button type="button" className="button" onClick={() => { setLooking(false); onPickIcon(); }}><Icon name="palette" />{t("apps.changeIcon")}</button>}
    </div>}
    <div className="group-hero-text">
      <input className="group-hero-name" aria-label={t("apps.rename")} autoFocus={naming} onFocus={naming ? (event) => event.target.select() : undefined} value={item.name || ""} placeholder={t("group.new")} maxLength={80} onChange={(event) => onChange({ name: event.target.value }, true)} />
      <p>{t("library.groupItems").replace("{n}", () => String(item.children?.length || 0))}</p>
    </div>
    <div className="group-hero-actions">
      <button type="button" className="button button-accent" onClick={onAdd}><Icon name="plus" />{t("library.addHere")}</button>
      <Menu label={t("library.more")} icon="more" iconOnly items={menu} />
    </div>
  </header>;
}
