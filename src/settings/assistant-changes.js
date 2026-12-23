/* A proposal told as a short list: what comes, what goes, what moves. */

const rows = (pins) => pins.flatMap((pin, index) => [{ pin, parent: null, index }, ...(pin.children || []).map((child, at) => ({ pin: child, parent: pin, index: at }))]);
const byId = (pins) => new Map(rows(pins).map((row) => [row.pin.id, row]));

/** `[{ kind: "add"|"remove"|"group"|"out"|"rename"|"order", pins, to? }]`,
 *  the largest things first. */
export function pinChanges(before, after) {
  const was = byId(before), now = byId(after);
  const changes = [];
  const list = (kind, found, more = {}) => { if (found.length) changes.push({ kind, pins: found.map((row) => row.pin), ...more }); };
  const real = (row) => row.pin.kind !== "separator";
  const added = [...now.values()].filter((row) => !was.has(row.pin.id) && real(row));
  list("add", added.filter((row) => row.pin.kind !== "group"));
  const gone = [...was.values()].filter((row) => !now.has(row.pin.id) && real(row));
  list("remove", gone.filter((row) => row.pin.kind !== "group"));
  // Into each group, whether it is new or was there.
  for (const group of after.filter((pin) => pin.kind === "group")) {
    list("group", (group.children || []).map((pin) => ({ pin })).filter(({ pin }) => was.get(pin.id)?.parent?.id !== group.id), { to: group });
  }
  list("out", [...now.values()].filter((row) => !row.parent && was.get(row.pin.id)?.parent));
  for (const { pin } of now.values()) {
    const old = was.get(pin.id)?.pin;
    if (old && old.name !== pin.name) changes.push({ kind: "rename", pins: [old], to: pin });
  }
  const order = (pins, other) => rows(pins).filter((row) => other.get(row.pin.id) && (other.get(row.pin.id).parent?.id || null) === (row.parent?.id || null)).map((row) => row.pin.id).join();
  if (order(before, now) !== order(after, was)) changes.push({ kind: "order", pins: [] });
  return changes;
}
