/* Shared pin / group helpers — keep dock.js and settings.jsx group rules
   and merge/kind detection from drifting apart. */

/** True when a pin can be drop-merged into a group with another pin. */
export function canMergeKind(kind) {
  return kind === "app" || kind === "widget" || kind === "folder" || kind === "action";
}

export function findPin(items, id) {
  for (const item of items || []) {
    if (item.id === id) return item;
    const child = findPin(item.children, id);
    if (child) return child;
  }
  return null;
}

export function updatePin(items, id, patch) {
  return items.map((item) => item.id === id ? { ...item, ...patch } : item.kind === 'group' ? { ...item, children: updatePin(item.children || [], id, patch) } : item);
}

export function removePin(items, id) {
  return normalizeGroups(items.filter((item) => item.id !== id).map((item) => item.kind === 'group' ? { ...item, children: removePin(item.children || [], id) } : item));
}

/** Move within the same row without dissolving a group or losing its children. */
export function movePinBy(items, id, delta) {
  if (delta !== -1 && delta !== 1) return items;
  const index = items.findIndex(item => item.id === id);
  if (index >= 0) {
    const target = index + delta;
    if (target < 0 || target >= items.length) return items;
    const next = [...items]; [next[index], next[target]] = [next[target], next[index]]; return next;
  }
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item.kind !== 'group') continue;
    const children = movePinBy(item.children || [], id, delta);
    if (children !== item.children) { const next = [...items]; next[i] = { ...item, children }; return next; }
  }
  return items;
}

/** Put loose pins into a new group where the first of them was. */
export function groupPins(items, ids, group) {
  const members = items.filter((item) => ids.includes(item.id));
  if (members.length < 2) return items;
  const at = items.indexOf(members[0]);
  return items.flatMap((item, index) => index === at ? [{ ...group, children: members }] : members.includes(item) ? [] : [item]);
}

/** Replace a group with its members at the same position in a single edit. */
export function ungroupPin(items, id) {
  const index = items.findIndex(item => item.id === id && item.kind === 'group');
  if (index < 0) return items;
  return [...items.slice(0, index), ...(items[index].children || []), ...items.slice(index + 1)];
}

/** One committed edit for either adding a candidate or moving a saved pin. */
export function placePin(items, pin, { beforeId, groupId } = {}) {
  if (beforeId === pin.id || groupId === pin.id) return items;
  if (groupId && (pin.kind === 'group' || !canMergeKind(pin.kind))) return items;
  const destination = groupId && findPin(items, groupId);
  if (groupId && destination?.kind !== 'group') return items;
  // Keep the destination intact while removing a child from its own group.
  const strip = (rows) => rows.filter((item) => item.id !== pin.id).map((item) => item.kind === 'group' ? { ...item, children: strip(item.children || []) } : item);
  let next = strip(items);
  if (groupId) {
    // Inside a group, `beforeId` names the member it goes in front of.
    const children = [...(findPin(next, groupId)?.children || [])];
    const at = beforeId ? children.findIndex((item) => item.id === beforeId) : -1;
    children.splice(at < 0 ? children.length : at, 0, pin);
    next = updatePin(next, groupId, { children });
  } else {
    const at = next.findIndex((item) => item.id === beforeId);
    next.splice(at < 0 ? next.length : at, 0, pin);
  }
  return normalizeGroups(next);
}

/** Move several pins, in that order, before `beforeId` (or to the end) of a
 * group or of the bar. Groups do not go inside groups. */
export function placePins(items, ids, { groupId, beforeId } = {}) {
  const row = groupId ? findPin(items, groupId)?.children || [] : items;
  let at = beforeId ? row.findIndex((item) => item.id === beforeId) : row.length;
  // Before one that moves too means before the next that stays.
  while (at >= 0 && row[at] && ids.includes(row[at].id)) at++;
  const anchor = row[at]?.id;
  return ids.map((id) => findPin(items, id)).filter(Boolean)
    .reduce((next, pin) => placePin(next, pin, { groupId, beforeId: anchor }), items);
}

const KINDS = ["app", "action", "folder", "group", "widget", "trash"];
/** Put the bar in order "name", "used" (`rankOf` gives each app its place) or
 * "kind". Separators divide it, and each part is ordered on its own. By name
 * or by use only apps, folders and groups trade places; the rest stays put. */
export function sortPins(items, by, { nameOf = (item) => item.name || "", rankOf = () => Infinity } = {}) {
  const compare = {
    name: (a, b) => nameOf(a).localeCompare(nameOf(b)),
    used: (a, b) => { const x = rankOf(a), y = rankOf(b); return x === y ? 0 : x - y; },
    kind: (a, b) => KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind),
  }[by];
  const moves = (item) => by === "kind" || ["app", "folder", "group"].includes(item.kind);
  const out = [];
  let part = [];
  const flush = () => {
    const sorted = part.filter(moves).sort(compare);
    out.push(...part.map((item) => (moves(item) ? sorted.shift() : item)));
    part = [];
  };
  for (const item of items) if (item.kind === "separator") { flush(); out.push(item); } else part.push(item);
  flush();
  return out;
}

const pathId = (path) => String(path || "").replaceAll("\\", "/").replace(/\/+$/, "").toLowerCase();

/** The pin that already opens `path`, on the bar or inside a group.
 * `identities` maps a path to the app behind it, so a shortcut and its .exe
 * count as the same app. A pin with its own arguments is a different thing. */
export function findSamePin(items, path, identities = {}) {
  const id = (value) => identities[value] || pathId(value);
  const wanted = id(path);
  const look = (rows) => {
    for (const item of rows || []) {
      if (["app", "folder"].includes(item.kind) && item.path && !item.args?.length && id(item.path) === wanted) return item;
      const child = look(item.children);
      if (child) return child;
    }
    return null;
  };
  return look(items);
}

/** Put `pins` at `index` on the bar, taking out any that were already
 * somewhere else, so a drop moves instead of duplicating. */
export function insertPins(items, pins, index) {
  const moving = new Set(pins.map((pin) => pin.id));
  const before = index == null ? items.length : Math.max(0, Math.min(index, items.length));
  const at = before - items.slice(0, before).filter((item) => moving.has(item.id)).length;
  const rest = items.filter((item) => !moving.has(item.id))
    .map((item) => item.kind === "group" ? { ...item, children: (item.children || []).filter((child) => !moving.has(child.id)) } : item);
  return [...rest.slice(0, at), ...pins, ...rest.slice(at)];
}

export function settingsPin() {
  return { id: crypto.randomUUID(), kind: 'action', action: 'settings', name: 'Booki', path: '', args: [] };
}

/** Detect pin kind for a filesystem path (dir → folder, else app). */
export async function kindForPath(path, isDirFn) {
  if (!path) return "app";
  try {
    if (typeof isDirFn === "function" && (await isDirFn(path))) return "folder";
  } catch (_) {
    /* fall through */
  }
  return "app";
}

/** Named containers keep their identity until the user explicitly ungroups
 * or removes them. Adding the first app and unrelated saves must not erase a
 * group's name, position, icon or future destination. */
const RETIRED_WIDGETS = new Set(["cloud"]);
export function normalizeGroups(pinned) {
  return (pinned || [])
    .filter((pin) => !(pin.kind === "widget" && RETIRED_WIDGETS.has(pin.widget)))
    .map((pin) => pin.kind === "group"
      ? { ...pin, children: (pin.children || []).filter((child) => !(child.kind === "widget" && RETIRED_WIDGETS.has(child.widget))) }
      : pin);
}

/** Widgets Booki no longer offers; a pin left from an older version is
 * dropped instead of drawing an empty card. */

/** Pins in the exact shape Rust's PinnedApp saves them, defaults included.
 * A pin built here (no widget/style/icon/children/recents) otherwise differs
 * from the saved copy, which made Settings report false save conflicts. */
export function canonicalPins(pinned) {
  return (pinned || []).map((pin) => ({
    id: pin.id,
    name: pin.name ?? "",
    path: pin.path ?? "",
    args: pin.args ?? [],
    kind: pin.kind ?? "app",
    ...(pin.action != null ? { action: pin.action } : {}),
    widget: pin.widget ?? null,
    style: pin.style ?? null,
    icon: pin.icon ?? null,
    ...(pin.hotkey ? { hotkey: pin.hotkey } : {}),
    children: canonicalPins(pin.children),
    recents: pin.recents ?? [],
    ...(pin.keep ? { keep: true } : {}),
  }));
}

/** A comparison key for a pin list that ignores key order and missing defaults. */
export function pinsKey(pinned) {
  const stable = (value) => Array.isArray(value)
    ? value.map(stable)
    : value && typeof value === "object"
      ? Object.fromEntries(Object.keys(value).sort().map((key) => [key, stable(value[key])]))
      : value;
  return JSON.stringify(stable(canonicalPins(pinned)));
}

/** Build a pin from a filesystem path. */
export function mkPin(path, kind = "app") {
  const file = String(path || "").replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "App";
  const name = file.replace(/\.(exe|lnk|bat|cmd)$/i, "");
  return {
    id: Math.random().toString(36).slice(2, 9),
    name,
    path,
    args: [],
    kind: kind === "folder" ? "folder" : "app",
  };
}

/** Merge pin `fromId` onto `toId` → a group at `toId`'s index. */
export function mergePins(pinned, fromId, toId, newGroupName = "Group") {
  const fromI = pinned.findIndex((p) => p.id === fromId);
  const toI = pinned.findIndex((p) => p.id === toId);
  if (fromI < 0 || toI < 0 || fromI === toI) return pinned;
  const a = pinned[fromI];
  const b = pinned[toI];
  if (!canMergeKind(a.kind) || b.kind === "separator" || b.kind === "trash") return pinned;
  if (a.kind === "group") return pinned;
  const list = [...pinned];

  const uid = () => Math.random().toString(36).slice(2, 9);
  let group;
  if (b.kind === "group") {
    group = { ...b, children: [...(b.children || []), a] };
  } else {
    group = {
      id: uid(),
      name: newGroupName,
      path: "",
      args: [],
      kind: "group",
      children: [b, a],
    };
  }
  const withoutFrom = list.filter((_, i) => i !== fromI);
  const newTo = withoutFrom.findIndex((p) => p.id === toId);
  if (newTo < 0) return list;
  withoutFrom.splice(newTo, 1, group);
  return withoutFrom;
}

/** Pull a child onto the dock, preserving the named container. */
export function takeOutOfGroup(pinned, groupId, childId) {
  const list = pinned.map((p) =>
    p.kind === "group" ? { ...p, children: [...(p.children || [])] } : p
  );
  const gi = list.findIndex((p) => p.id === groupId);
  if (gi < 0) return { pinned: list, reopenId: null };
  const grp = list[gi];
  const ci = (grp.children || []).findIndex((c) => c.id === childId);
  if (ci < 0) return { pinned: list, reopenId: null };
  const [child] = grp.children.splice(ci, 1);
  list.splice(gi + 1, 0, child);
  return { pinned: list, reopenId: grp.id };
}

/** Where a pin was, to put it back there. */
export function placeOf(pinned, id) {
  for (const [index, item] of pinned.entries()) {
    if (item.id === id) return { pin: item, groupId: null, index };
    const at = (item.children || []).findIndex((child) => child.id === id);
    if (at >= 0) return { pin: item.children[at], groupId: item.id, index: at };
  }
  return null;
}
/** Put pins back where they were. They are kept from now on, installed or not. */
export function putBack(pinned, places) {
  let next = pinned;
  for (const { pin, groupId, index } of [...places].sort((a, b) => a.index - b.index)) {
    if (findPin(next, pin.id)) continue;
    const insert = (row) => [...row.slice(0, index), { ...pin, keep: true }, ...row.slice(index)];
    next = groupId && next.some((item) => item.id === groupId) ? next.map((item) => (item.id === groupId ? { ...item, children: insert(item.children || []) } : item)) : insert(next);
  }
  return next;
}
