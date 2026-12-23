/* Which changing readings (the PC's load, Wi-Fi, Bluetooth, the
   batteries of the devices) someone is looking
   at. Rust takes them only then (on_screen.rs). */
import { dock as dockApi } from "../api.js";

const holders = new Set();
let told = "";
function tell() {
  const kinds = [...new Set([...holders].flatMap((holder) => holder.kinds))].sort();
  if (kinds.join() === told) return;
  told = kinds.join();
  dockApi.followReadings(kinds).catch(() => { told = ""; });
}

/** One place that shows them: the bar, or an open panel. */
export function interest() {
  const holder = { kinds: [] };
  return {
    want: (kinds) => { holder.kinds = kinds.filter(Boolean); holders.add(holder); tell(); },
    release: () => { holders.delete(holder); tell(); },
  };
}
