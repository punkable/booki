/* Cards with several things to show take turns, from what is already read. */
import { S } from "../state.js";
import { canTurnAi, turnAi } from "./ai.js";
import { canTurnDevices, turnDevices } from "./devices.js";

let timer = 0;
const resting = (type) => document.querySelector(`.tile.widget[data-widget="${type}"]:is(:hover, :focus-within)`);

export function stopRotation() { clearInterval(timer); timer = 0; }
/** Turn while there is something to turn; unpinning the card lets it go. */
export function syncRotation() {
  if (!canTurnDevices() && !canTurnAi()) { stopRotation(); return; }
  if (timer) return;
  timer = setInterval(() => {
    if (S.hiddenState || S.displayOff) return;
    // Hold still while the pointer rests on the card, so it can be read.
    if (canTurnDevices() && !resting("devices")) turnDevices();
    if (canTurnAi() && !resting("ai")) turnAi();
  }, 6000);
}
