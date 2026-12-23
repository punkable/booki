/* The pinned apps follow what is installed: Rust finds their proper names,
   where an update moved them and which ones are gone; this applies it. An app
   leaves the dock only after two looks some minutes apart — an updater takes
   its program away for a moment. Nobody is interrupted for it: it is written
   down in Settings › Notices, with a way back. */

import { dock as dockApi, isTauri, logMessage } from "../api.js";
import { placeOf, updatePin } from "../pins.js";
import { note } from "../activity.js";
import { S } from "./state.js";
import { findPinnedById } from "./helpers.js";
import { persist } from "./config-sync.js";
import { render } from "./render.js";
import { reframe } from "./frame.js";
import { singleFlight } from "./async-cache.js";

const LOOK_AGAIN = 3 * 60000;
const RETRY = 5000;

/** Every app of the bar and its groups, except the ones kept on purpose. */
function appPins(items = []) {
  return items.flatMap((item) => (item.kind === "group" ? appPins(item.children)
    : item.kind === "app" && item.path && !item.keep ? [item] : []));
}

/** Remove pins wherever they are; a group stays, even with one item left. */
function withoutPins(items, ids) {
  return items.filter((item) => !ids.has(item.id))
    .map((item) => (item.kind === "group" ? { ...item, children: withoutPins(item.children || [], ids) } : item))
    .filter((item) => item.kind !== "group" || item.children.length || !items.some((old) => old.id === item.id && old.children?.length));
}

/** Which of the missing apps may go now. A whole dock missing at once is not
 *  someone uninstalling: nothing is touched then. */
function confirmedGone(gone, firstSeen, now, total) {
  for (const id of [...firstSeen.keys()]) if (!gone.includes(id)) firstSeen.delete(id);
  for (const id of gone) if (!firstSeen.has(id)) firstSeen.set(id, now);
  if (gone.length >= 5 && gone.length > total / 2) return [];
  return gone.filter((id) => now - firstSeen.get(id) >= LOOK_AGAIN);
}

const firstSeen = new Map();
let timer = null;
let known = "";
const signature = () => appPins(S.cfg?.pinned).map((pin) => `${pin.id}|${pin.path}`).join("\n");

function later(delay) { clearTimeout(timer); timer = setTimeout(look, delay); }

const look = singleFlight(async () => {
  if (!S.cfg) return;
  // Not under someone's hand.
  if (S.dragging || S.press || S.stackOpen) return later(RETRY);
  const pins = appPins(S.cfg.pinned);
  known = signature();
  if (!pins.length) return;
  let found;
  try { found = await dockApi.checkPins(pins.map(({ id, name, path }) => ({ id, name: name || "", path }))); }
  catch (error) { logMessage("warn", `pin check: ${error}`); return; }
  if (!found) return later(LOOK_AGAIN);
  const asked = new Map(pins.map((pin) => [pin.id, { name: pin.name, path: pin.path }]));
  const unchanged = (id) => {
    const live = findPinnedById(id), was = asked.get(id);
    return !!live && !!was && live.path === was.path && live.name === was.name;
  };
  let next = S.cfg.pinned;
  for (const { id, name, path } of found) {
    if ((name || path) && unchanged(id)) next = updatePin(next, id, { ...(name ? { name } : {}), ...(path ? { path } : {}) });
  }
  const gone = found.filter((item) => item.gone && unchanged(item.id)).map((item) => item.id);
  const leaving = confirmedGone(gone, firstSeen, Date.now(), pins.length);
  const before = S.cfg.pinned;
  const places = leaving.map((id) => placeOf(before, id)).filter(Boolean);
  if (leaving.length) next = withoutPins(next, new Set(leaving));
  if (next !== before) {
    S.cfg.pinned = next;
    if (!(await persist())) return;
    known = signature();
    await render(); reframe();
  }
  if (places.length) void note("gone", places.map(({ pin }) => pin.name), { pins: places });
  if (gone.length > leaving.length) later(LOOK_AGAIN + 1000);
});

/** Pins came or moved: the new ones may have a file name for a name. */
export function pinsMayHaveChanged() { if (known && signature() !== known) later(1200); }

export function startPinCare(delay) {
  if (!isTauri) return;
  later(delay);
  // Installing or removing touches the Start menu many times in a row.
  dockApi.onSystemChange("catalog", () => later(8000)).catch(() => {});
}
