/* Widget catalog and per-instance settings, separated into accessible steps. */
import React, { useEffect, useRef, useState } from "react";
import { t } from "../../i18n.js";
import { icon } from "../../icons.js";
import { WIDGET_ORDER, WIDGET_META, WIDGET_GLYPHS, canonicalWidget, widgetDisplayName } from "../../widgets-meta.js";
import { WidgetContent, WidgetConnections } from "../widget-content.jsx";
import { pluginsForWidget } from "../../widget-integrations.js";
import { findPin, updatePin, removePin } from "../../pins.js";
import { WidgetPreview } from "../dock-preview.jsx";
import { AccentPicker } from "../color-pick.jsx";
import { PinHotkey } from "../controls.jsx";
import { BreadcrumbHeader, Icon, PageHeader, Row, SegmentedControl } from "../ui.jsx";

const name = (widget) => widgetDisplayName(widget, t);
const CATEGORIES = [["time", "widgets.time"], ["system", "overhaul.system"], ["media", "w.media"], ["tools", "design.utilityWidgets"]];
const glyph = (widget) => ({ __html: icon(WIDGET_GLYPHS[widget] || "sparkles") });

/** Settings of one widget copy: a pivot of tabs, the live preview always in view. */
function WidgetFields({ item, cfg, set, onChange }) {
  const [step, setStep] = useState(0);
  const style = item.style || {};
  const patch = (next) => onChange({ ...style, ...next });
  const steps = ["content", "appearance", ...(pluginsForWidget(item.widget).length ? ["connections"] : [])];
  const active = steps[step];
  const base = `widget-step-${item.id}`;
  const selectStep = (index, focus = false) => { setStep(index); if (focus) document.getElementById(`${base}-${steps[index]}`)?.focus(); };
  return <div className="widget-settings-workspace">
    <div role="tablist" aria-label={t("widgetFlow.steps")} className="widget-settings-tabs" onKeyDown={(event) => {
      if (!["ArrowRight", "ArrowLeft", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      selectStep(event.key === "Home" ? 0 : event.key === "End" ? steps.length - 1 : (step + (event.key === "ArrowRight" ? 1 : steps.length - 1)) % steps.length, true);
    }}>{steps.map((name, index) => <button type="button" role="tab" key={name} id={`${base}-${name}`} aria-controls={`${base}-panel`} aria-selected={step === index} tabIndex={step === index ? 0 : -1} onClick={() => selectStep(index)}>{t(`widgetFlow.${name}`)}</button>)}</div>
    <section id={`${base}-panel`} role="tabpanel" aria-labelledby={`${base}-${active}`} tabIndex={0} className="widget-settings-panel">
      {active === "content" && <WidgetContent item={item} cfg={cfg} set={set} patch={patch} />}
      {active === "connections" && <WidgetConnections widget={item.widget} />}
      {active === "appearance" && <>
        <Row label={t("w.variant")}><SegmentedControl value={["glass", "solid", "minimal"].includes(style.variant) ? style.variant : "glass"} onChange={(variant) => patch({ variant })} options={[{ value: "glass", label: t("w.v.glass") }, { value: "solid", label: t("w.v.solid") }, { value: "minimal", label: t("w.v.minimal") }]} /></Row>
        {item.widget !== "system" && <Row label={t("overhaul.widgetSize")} stack><SegmentedControl value={String(style.span || "auto")} onChange={(value) => patch({ span: value === "auto" ? null : Number(value) })} options={[{ value: "auto", label: t("overhaul.automatic") }, ...[1, 2, 3].map((n) => ({ value: String(n), label: t(`w.span${n}`) }))]} /></Row>}
        <Row label={t("w.color")} stack><AccentPicker value={style.color || WIDGET_META[item.widget]?.accent || cfg.accent} onChange={(color) => patch({ color })} /></Row>
      </>}
    </section>
  </div>;
}

/** What it looks like, its name and a + that puts it on the dock. */
function CatalogCard({ widget, count, style, onOpen, onAdd }) {
  const meta = WIDGET_META[widget];
  return <li className="card catalog-card" data-widget={widget} style={{ "--widget-accent": meta.accent }}>
    <button type="button" className="catalog-open" aria-label={`${name(widget)}${count ? `, ${t("widget.pinned")}` : ""}`} onClick={onOpen}>
      <span className="catalog-preview" aria-hidden="true"><WidgetPreview widget={widget} style={style} size={widget === "system" ? 32 : 40} />
        {count > 0 && <span className="catalog-badge" title={t("gallery.onDock")}><Icon name="check" />{count > 1 && count}</span>}</span>
      <span className="catalog-title">{name(widget)}</span>
      <span className="catalog-desc">{t(meta.desc)}</span>
    </button>
    <button type="button" className="icon-button catalog-add" title={t(count ? "gallery.another" : "widget.add")} aria-label={t(count ? "gallery.anotherNamed" : "widgetFlow.addNamed").replace("{name}", () => name(widget))} onClick={onAdd}><Icon name="plus" /></button>
  </li>;
}

/** The widgets on the dock, in its order, as they look; a click opens them. */
function OnDock({ pins, onPick, onOrder }) {
  return <section className="widgets-on-dock" aria-labelledby="widgets-on-dock-title">
    <header className="section-head"><h2 id="widgets-on-dock-title">{t("gallery.onDock")}<span className="count">{pins.length}</span></h2>
      {pins.length > 1 && <button type="button" className="button" onClick={onOrder}><Icon name="sort" />{t("gallery.order")}</button>}</header>
    <ul>{pins.map((pin) => <li key={pin.id}><button type="button" className="card" data-pin-id={pin.id} style={{ "--widget-accent": pin.style?.color || WIDGET_META[pin.widget]?.accent }}
      aria-label={t("widgetFlow.configureNamed").replace("{name}", () => pin.style?.device || name(pin.widget))} onClick={() => onPick(pin.id)}>
      <span className="catalog-preview" aria-hidden="true"><WidgetPreview widget={pin.widget} style={pin.style} size={pin.widget === "system" ? 32 : 40} /></span>
      <span className="on-dock-name"><span>{pin.style?.device || name(pin.widget)}{pin.group && <small>{pin.group}</small>}</span></span>
    </button></li>)}</ul>
  </section>;
}

/** Every widget pin, those inside groups with their group's name. */
const widgetPins = (pinned, group = "") => pinned.flatMap((pin) => pin.kind === "widget" && canonicalWidget(pin.widget) ? [{ ...pin, widget: canonicalWidget(pin.widget), group }]
  : pin.kind === "group" ? widgetPins(pin.children || [], pin.name || t("group.new")) : []);
const fold = (value) => value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
/** Words people look for that are not in a widget's name or description. */
const ALSO = { ai: "ChatGPT Claude Codex OpenCode Hermes Cursor", devices: "USB Bluetooth" };

export function WidgetsPage({ cfg, set, navigate, focusedPin, startAdding = false }) {
  const [selectedId, selectId] = useState(focusedPin || null);
  const [draft, setDraft] = useState(null);
  const [query, setQuery] = useState("");
  const library = useRef(null);
  const saved = findPin(cfg.pinned, selectedId);
  const selected = saved?.kind === "widget" ? saved : draft;
  const pins = widgetPins(cfg.pinned);
  useEffect(() => {
    if (!startAdding || focusedPin) return;
    library.current?.scrollIntoView({ block: "start" });
    library.current?.querySelector("input")?.focus({ preventScroll: true });
  }, [startAdding, focusedPin]);
  const fresh = (widget) => ({ id: crypto.randomUUID(), kind: "widget", widget, name: name(widget), path: "", args: [], style: {} });
  // One on the dock opens as it is; another as a draft to try before adding.
  const open = (widget) => {
    const pin = pins.find((item) => item.widget === widget);
    selectId(pin?.id || null); setDraft(pin ? null : fresh(widget));
  };
  const add = (widget) => set({ pinned: [...cfg.pinned, fresh(widget)] });
  const change = (style) => {
    if (saved) set({ pinned: updatePin(cfg.pinned, saved.id, { style }) });
    else setDraft((item) => ({ ...item, style }));
  };
  const words = fold(query).trim().split(/\s+/).filter(Boolean);
  const matches = (widget) => { const text = fold(`${name(widget)} ${t(WIDGET_META[widget].desc)} ${ALSO[widget] || ""}`); return words.every((word) => text.includes(word)); };
  const shelves = CATEGORIES.map(([id, label]) => [label, WIDGET_ORDER.filter((widget) => WIDGET_META[widget].category === id && matches(widget))]).filter(([, widgets]) => widgets.length);
  const instances = selected ? pins.filter((pin) => pin.widget === canonicalWidget(selected.widget)) : [];
  // The page is drawn anew on return, so focus finds the widget again.
  const back = () => {
    const id = saved?.id, widget = selected?.widget;
    selectId(null); setDraft(null);
    requestAnimationFrame(() => (document.querySelector(`.widgets-on-dock [data-pin-id="${CSS.escape(id || "")}"]`)
      || document.querySelector(`.catalog-card[data-widget="${CSS.escape(widget || "")}"] .catalog-open`))?.focus());
  };
  if (selected) return <>
    <BreadcrumbHeader parent={t("tab.widgets")} title={saved?.style?.device || name(selected.widget)} onBack={back} />
    <div className="inspector widget-sheet widget-page" style={{ "--widget-accent": WIDGET_META[selected.widget]?.accent }}>
      <header className="widget-page-hero">
        <span className="catalog-preview"><WidgetPreview widget={selected.widget} style={selected.style || {}} size={56} /></span>
        <div className="widget-page-text">
          <h2><span className="catalog-icon" dangerouslySetInnerHTML={glyph(selected.widget)} />{name(selected.widget)}</h2>
          <p>{saved ? (saved.group ? t("gallery.inGroup").replace("{group}", () => saved.group) : t("gallery.onDock")) : t(WIDGET_META[selected.widget]?.desc || "widget.defaultDesc")}</p>
          {saved && instances.length > 1 && <label className="widget-page-instance"><span>{t("widgetFlow.instance")}</span><select className="text-field" aria-label={t("widgetFlow.instance")} value={saved.id} onChange={(event) => selectId(event.target.value)}>{instances.map((pin, index) => <option key={pin.id} value={pin.id}>{pin.style?.device || pin.name || name(pin.widget)} · {pin.group || t("tab.dock")} · {index + 1}</option>)}</select></label>}
        </div>
        <div className="widget-page-actions">
          {saved
            ? <button type="button" className="button button-danger-subtle" onClick={() => { set({ pinned: removePin(cfg.pinned, saved.id) }); back(); }}><Icon name="trash" />{t("apps.remove")}</button>
            : <button type="button" className="button button-accent" onClick={() => { set({ pinned: [...cfg.pinned, draft] }); selectId(draft.id); setDraft(null); }}><Icon name="plus" />{t("widget.add")}</button>}
        </div>
      </header>
      <WidgetFields key={`${selected.id}:${selected.widget}`} item={selected} cfg={cfg} set={set} onChange={change} />
      {saved && <div className="ui-group pin-hotkey"><PinHotkey pin={saved} onChange={(hotkey) => set({ pinned: updatePin(cfg.pinned, saved.id, { hotkey }) })} /></div>}
    </div>
  </>;
  return <>
    <PageHeader glyph="widgets" title={t("tab.widgets")}>{t("apps.widgetsHint")}</PageHeader>
    {pins.length > 0 && <OnDock pins={pins} onPick={(id) => { setDraft(null); selectId(id); }} onOrder={() => navigate("apps")} />}
    <section ref={library} className="widget-library" aria-labelledby="widget-library-title">
      <header className="section-head"><h2 id="widget-library-title">{t("gallery.explore")}</h2>
        <label className="search-field"><Icon name="search" /><input type="search" aria-label={t("design.widgetsSearch")} placeholder={t("design.widgetsSearch")} value={query} onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => { if (event.key === "Escape" && query) { event.preventDefault(); event.stopPropagation(); setQuery(""); } }} /></label></header>
      {shelves.map(([label, widgets]) => <section key={label}><h3>{t(label)}</h3>
        <ul className="catalog-grid">{widgets.map((widget) => { const here = pins.filter((pin) => pin.widget === widget); return <CatalogCard key={widget} widget={widget} count={here.length} style={here[0]?.style} onOpen={() => open(widget)} onAdd={() => add(widget)} />; })}</ul></section>)}
      {!shelves.length && <p className="empty" role="status">{t("add.none")}</p>}
    </section>
  </>;
}
