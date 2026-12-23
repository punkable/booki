/* The microphone pin: whether Hex is listening. */
import { t } from "../i18n.js";
import { captureState } from "../live-state.js";
import { isDictate, isHexApp } from "../partners.js";
import { dockEl } from "./dom.js";
import { S } from "./state.js";
import { setTileLabel } from "./tooltip.js";

// Hex is listening while it holds the microphone; Windows says so by itself.
let listening = false;
function paintDictation() {
  for (const tile of dockEl.querySelectorAll('[data-action="dictate"]')) {
    tile.classList.toggle("is-listening", listening);
    setTileLabel(tile, t(listening ? "hex.listening" : "hex.dictate"));
  }
}
function has(pins = S.cfg?.pinned || []) { return pins.some((pin) => isDictate(pin) || has(pin.children || [])); }
let following = false;
/** Follow it once there is a pin that shows it. */
export function followDictation() {
  if (!following && has()) {
    following = true;
    captureState.subscribe((use) => { listening = !!use?.microphone?.some(isHexApp); paintDictation(); });
  }
  paintDictation();
}
