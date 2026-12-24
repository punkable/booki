/* The themes, each painted with what it gives. Resting on one tries it on the
   preview above; a click keeps it. The last one is yours to make. */
import React from "react";
import { t } from "../i18n.js";
import { resolveGlassTint, surfaceAlpha, surfaceForeground } from "../surface.js";
import { paintedLook } from "../system-look.js";
import { family } from "../themes.js";
import { Icon } from "./ui.jsx";

const NAMES = { booki: "Booki", windows: "Windows" };
export const themeName = (theme) => (!theme ? t("themes.own") : NAMES[theme.id] || t(theme.id.startsWith("#") ? `hue.${family(theme.id)}` : `themes.${theme.id}`));

export function ThemeGallery({ cfg, themes, active, mine, onTry, onPick, onOwn }) {
  const chosen = active ? themes.indexOf(active) : themes.length;
  const walk = (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const tiles = [...event.currentTarget.children];
    tiles[(tiles.indexOf(document.activeElement) + step + tiles.length) % tiles.length]?.focus();
  };
  const tile = (theme, index, props, art) => <button key={theme?.id || "own"} type="button" role="radio" aria-checked={index === chosen} tabIndex={index === chosen ? 0 : -1} {...props}>
    <span className="theme-tile-art" aria-hidden="true">{art}</span>
    <span className="theme-tile-name">{themeName(theme)}{index === chosen && <Icon name="check" />}</span>
  </button>;
  return <div className="theme-gallery" role="radiogroup" aria-label={t("themes.title")} onKeyDown={walk} onPointerLeave={() => onTry(null)}>
    {themes.map((theme, index) => {
      const look = paintedLook({ ...cfg, ...theme.patch, surfaceStyle: "acrylic", reduceTransparency: false });
      return tile(theme, index, {
        className: `theme-tile${theme.desk ? " from-desk" : ""}`, "data-theme-id": theme.id,
        style: { "--fill": resolveGlassTint(look) || "var(--surface-tint)", "--alpha": `${Math.round(surfaceAlpha(look) * 100)}%`, "--tile-ink": surfaceForeground(look) || "var(--ink)", "--tile-accent": look.accent },
        onPointerEnter: () => onTry(theme), onFocus: (event) => { if (event.currentTarget.matches(":focus-visible")) onTry(theme); }, onBlur: () => onTry(null), onClick: () => onPick(theme),
      }, <span className="theme-tile-dock"><i /><i /><i /><b /></span>);
    })}
    {tile(null, themes.length, { className: `theme-tile own${mine ? " mine" : ""}`, style: { "--mine": mine }, onPointerEnter: () => onTry(null), onClick: onOwn }, <Icon name="dropper" />)}
  </div>;
}
