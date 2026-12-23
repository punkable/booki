/* A colour by eye: a strip of hues, one of light, a dropper for any point of
   the screen and its exact code. */
import React, { useEffect, useRef, useState } from "react";
import { t } from "../i18n.js";
import { BOOKI_TAN } from "../palette.js";
import { observePlatformPreferences, platformSnapshot } from "../platform-preferences.js";
import { colourAt, lightOf } from "../themes.js";
import { toOklch } from "../util-color.js";
import { Icon } from "./ui.jsx";

const HEX = /^#?[0-9a-f]{6}$/i;
const hexOf = (value) => `#${String(value || "").replace(/^#/, "").toLowerCase()}`;
function Strip({ label, value, max, stops, thumb, onChange, text }) {
  return <label className="color-strip" style={{ "--track": `linear-gradient(90deg, ${stops.join(", ")})`, "--thumb": thumb }}>
    <span>{label}</span>
    <input type="range" min={0} max={max} step={1} value={value} aria-label={label} aria-valuetext={text} onChange={(event) => onChange(Number(event.target.value))} />
  </label>;
}

/** Type or paste an exact colour. Applies once it is a whole one. */
function HexField({ value, onChange }) {
  const [text, setText] = useState(value.toUpperCase());
  useEffect(() => setText(value.toUpperCase()), [value]);
  return <input className="color-code" type="text" spellCheck={false} maxLength={7} aria-label={t("ap.hex")} data-invalid={!HEX.test(text) || undefined} value={text}
    onChange={(event) => { setText(event.target.value); if (HEX.test(event.target.value) && hexOf(event.target.value) !== value) onChange(hexOf(event.target.value)); }}
    onBlur={() => { if (!HEX.test(text)) setText(value.toUpperCase()); }} />;
}

/** Any colour by eye. `children`: colours to copy from somewhere. */
export function ColorPick({ value: raw, onChange, label, children }) {
  const value = HEX.test(raw || "") ? hexOf(raw) : BOOKI_TAN;
  const now = toOklch(value);
  // A grey has no hue: keep the last one, so the strip does not jump.
  const lastHue = useRef(now.h);
  if (now.c > 0.012) lastHue.current = now.h;
  const hue = Math.round(lastHue.current) % 360, light = lightOf(value);
  const drop = () => new window.EyeDropper().open().then(({ sRGBHex }) => { if (HEX.test(sRGBHex)) onChange(hexOf(sRGBHex)); }).catch(() => { /* left with Escape */ });
  return <div className="color-pick" role="group" aria-label={label}>
    <Strip label={t("pick.hue")} value={hue} max={359} thumb={value} text={`${hue}°`} stops={Array.from({ length: 13 }, (_, i) => colourAt(i * 30, light))}
      onChange={(next) => { lastHue.current = next; onChange(colourAt(next, light)); }} />
    <Strip label={t("pick.light")} value={Math.round(light * 100)} max={100} thumb={value} text={`${Math.round(light * 100)}%`} stops={Array.from({ length: 9 }, (_, i) => colourAt(hue, i / 8))}
      onChange={(next) => onChange(colourAt(hue, next / 100))} />
    <div className="color-exact">
      <HexField value={value} onChange={onChange} />
      {typeof window.EyeDropper === "function" && <button type="button" className="button" onClick={drop}><Icon name="dropper" />{t("pick.screen")}</button>}
      {children}
    </div>
  </div>;
}

/** What Windows reports about colour, kept up to date. */
export function useSurroundings() {
  const [seen, setSeen] = useState(platformSnapshot);
  useEffect(() => observePlatformPreferences((value) => setSeen(value)), []);
  return seen;
}
const Dot = ({ colour }) => <span className="source-dot" style={{ "--sw": colour }} aria-hidden="true" />;

/** The accent of one widget; Windows' and the wallpaper's can be copied. */
export function AccentPicker({ value, onChange }) {
  const seen = useSurroundings();
  const copy = (hex, label) => hex && <button type="button" className="button" onClick={() => onChange(hex)}><Dot colour={hex} />{label}</button>;
  return <ColorPick value={value} label={t("ap.accent")} onChange={onChange}>
    {copy(seen?.accent, t("ap.systemShort"))}{copy(seen?.wallpaper?.accent, t("ap.wallpaperShort"))}
  </ColorPick>;
}
