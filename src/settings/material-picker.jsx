/* What the dock is made of. Each one is painted over the same piece of desktop,
   with a page on it: what is seen of the page through the bar is what tells
   them apart. Resting on one tries it on the preview above. */
import React from "react";
import { t } from "../i18n.js";
import { SURFACE_STYLES, glassFillColor, surfaceAlpha } from "../surface.js";
import { paintedLook } from "../system-look.js";
import { Icon } from "./ui.jsx";

export function MaterialPicker({ cfg, value, onTry, onPick }) {
  const chosen = SURFACE_STYLES.indexOf(value);
  const walk = (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = (chosen + step + SURFACE_STYLES.length) % SURFACE_STYLES.length;
    onPick(SURFACE_STYLES[next]);
    event.currentTarget.children[next]?.focus();
  };
  return <div className="material-picker" role="radiogroup" aria-label={t("finish.title")} onKeyDown={walk} onPointerLeave={() => onTry(null)}>
    {SURFACE_STYLES.map((style, index) => {
      const look = paintedLook({ ...cfg, surfaceStyle: style, glassEffect: "", reduceTransparency: false });
      return <button key={style} type="button" role="radio" aria-checked={index === chosen} tabIndex={index === Math.max(0, chosen) ? 0 : -1} className="material-card" data-material={style}
        onPointerEnter={() => onTry(style)} onBlur={() => onTry(null)} onClick={() => onPick(style)}>
        <span className="material-scene" aria-hidden="true">
          <span className="material-page"><i /><i /><i /><i /><i /><i /><i /></span>
          <span className="material-bar" style={{ "--fill": glassFillColor(look), "--alpha": `${Math.round(surfaceAlpha(look) * 100)}%` }}><i /><i /><i /><i /></span>
        </span>
        <span className="material-name">{t(`finish.${style}`)}{index === chosen && <Icon name="check" />}</span>
        <span className="material-hint">{t(`finish.${style}Hint`)}</span>
      </button>;
    })}
  </div>;
}
