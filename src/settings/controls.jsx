/* Controls shared by the Settings pages. Native elements, styled in
   src/styles/settings.css; no component library. */
import React, { useEffect, useState } from "react";
import { dock as dockApi } from "../api.js";
import { t, curLang } from "../i18n.js";
import { formatHotkey, keyLabel, hotkeyFromEvent } from "./hotkey-labels.js";
import { Row } from "./ui.jsx";

export const LANG_OPTIONS = [
  { value: "system", key: "lang.system" },
  { value: "es", label: "Español" },
  { value: "en", label: "English" },
  { value: "pt", label: "Português" },
  { value: "fr", label: "Français" },
  { value: "de", label: "Deutsch" },
];

/** Edge and alignment, with a tiny screen showing where the bar goes. */
const EDGES = ["top", "bottom", "left", "right"];
const SLOTS = ["start", "center", "end"];
const slotLabel = (slot) => t(`be.notch${slot[0].toUpperCase()}${slot.slice(1)}`);

/** Where the dock lives: one picture of the screen, and you click where the
 *  dock should go. The twelve spots are one radio group (arrow keys walk
 *  them); the chosen one holds the dock, a hovered one previews it. With
 *  several screens, a menu above says which screen the picture is. */
export const positionEdges = ["bottom", "top", "left", "right"];
export const positionSlots = SLOTS;
export { slotLabel };
export function PositionPicker({ cfg, set, afterPlacement, monitors = [] }) {
  const edge = EDGES.includes(cfg.edge) ? cfg.edge : "bottom";
  const slot = SLOTS.includes(cfg.notchPosition) ? cfg.notchPosition : "center";
  const chosen = cfg.monitor ?? -1;
  const screen = monitors.find((m) => m.index === chosen) || monitors.find((m) => m.primary) || monitors[0];
  const ratio = screen ? Math.min(2.4, Math.max(1.25, screen.w / screen.h)) : 16 / 10;
  const spots = EDGES.flatMap((e) => SLOTS.map((s) => ({ e, s })));
  const current = spots.findIndex((p) => p.e === edge && p.s === slot);
  const pick = (p) => set({ edge: p.e, notchPosition: p.s }, afterPlacement);
  const name = (p) => `${t(`edge.${p.e}`)} · ${slotLabel(p.s)}`;
  const walk = (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = spots[(current + step + spots.length) % spots.length];
    pick(next);
    const map = event.currentTarget; // React clears it once this returns
    requestAnimationFrame(() => map.querySelector(`[data-spot="${next.e}-${next.s}"]`)?.focus());
  };
  // A small picture of the screen beside what it shows; the precise
  // controls are ordinary setting rows under it (see the Dock page).
  // A miniature desktop the width of the section: click a spot and a small
  // dock glides there; the current place reads as a chip on the screen.
  const vertical = edge === "left" || edge === "right";
  return <div className="position-picker">
    <div className="screen-map" style={{ aspectRatio: String(Math.max(ratio, 2.6)) }} role="radiogroup" aria-label={t("be.position")} onKeyDown={walk}>
      <span className="screen-window w1" aria-hidden="true" /><span className="screen-window w2" aria-hidden="true" />
      {spots.map((p) => {
        const on = p.e === edge && p.s === slot;
        return <button key={`${p.e}-${p.s}`} data-spot={`${p.e}-${p.s}`} type="button" role="radio" aria-checked={on} tabIndex={on ? 0 : -1}
          className={`screen-spot at-${p.e} slot-${p.s}`} aria-label={name(p)} title={name(p)} onClick={() => pick(p)}>
          <span className="screen-dock" />
        </button>;
      })}
      <span className={`screen-live-dock live-${edge} live-${slot}${vertical ? " vertical" : ""}`} aria-hidden="true"><i /><i /><i /><i /><i /></span>
      <span className="screen-chip" aria-live="polite">{name({ e: edge, s: slot })}</span>
      <span className="screen-hint">{t("be.positionHint")}</span>
    </div>
  </div>;
}

/** Records a shortcut with at least one modifier. */
export function HotkeyInput({ value, onChange, label }) {
  const capture = (e) => {
    if (e.key === "Tab") return;
    e.preventDefault();
    // Settings' own shortcuts (Ctrl+K searches) must not act on, or take the
    // focus from, the combination being recorded.
    e.stopPropagation();
    const accelerator = hotkeyFromEvent(e);
    if (accelerator) onChange(accelerator);
  };
  return <div className="hotkey">
    <input readOnly aria-label={label || t("sc.toggle")} value={formatHotkey(value, curLang())} placeholder={t("sc.press")} onKeyDown={capture} />
    {/* Always present so both shortcut rows line up; there is nothing to clear while empty. */}
    <button type="button" className="button" disabled={!value} onClick={() => onChange("")}>{t("sc.clear")}</button>
  </div>;
}

/** A group, widget or app's own shortcut. It is checked before it is kept: a
 *  combination that is in use is named and the previous one stays. */
export function PinHotkey({ pin, onChange }) {
  const [problem, setProblem] = useState("");
  useEffect(() => setProblem(""), [pin.id]);
  const choose = async (accelerator) => {
    setProblem("");
    if (!accelerator) { onChange(undefined); return; }
    const answer = await dockApi.hotkeyCheck(accelerator, pin.id).catch(() => "ok");
    if (answer && answer !== "ok") { setProblem(t(`sc.pin.${answer}`).replace("{keys}", () => formatHotkey(accelerator, curLang()))); return; }
    onChange(accelerator);
  };
  return <Row label={t("sc.pin")} hint={problem ? <span role="alert" className="hotkey-problem">{problem}</span> : t("sc.pinHint")}>
    <HotkeyInput label={t("sc.pin")} value={pin.hotkey || ""} onChange={choose} />
  </Row>;
}

const MODIFIERS = ["Ctrl", "Alt", "Shift", "Super"];
export function ModifierPicker({ cfg, onChange }) {
  const current = (cfg.hotkeyModifier || "Alt").split("+");
  const toggle = (key) => {
    const next = current.includes(key) ? current.filter((k) => k !== key) : [...current, key];
    const ordered = MODIFIERS.filter((k) => (next.length ? next : ["Alt"]).includes(k)).join("+");
    onChange(ordered);
  };
  return <div className="chips" role="group" aria-label={t("sc.posMod")}>
    {MODIFIERS.map((key) => <button key={key} type="button" className="chip" aria-pressed={current.includes(key)} onClick={() => toggle(key)}>{keyLabel(key, curLang())}</button>)}
  </div>;
}
