/* The dock as a list: its rows, and where a drag over them would drop.
   Pure, no DOM; tests/dock-list.test.mjs. */

/** Rows from first to last: the bar's pins, and under each open group its own. */
export function listRows(pinned, openIds = new Set(), groupId = null) {
  const inside = (group) => (group.children || []).map((item) => ({ item, groupId: group.id }));
  if (groupId) return inside(pinned.find((item) => item.id === groupId) || {});
  return pinned.flatMap((item) => [{ item, groupId: null }, ...(item.kind === "group" && openIds.has(item.id) ? inside(item) : [])]);
}

/** Where a drop at `x`, `y` goes. `rows` are listRows with their `top` and
 *  `bottom`; `inset` is how far in a group's own rows start.
 *  `into` names a group to go inside; otherwise `line` is the row the mark is
 *  drawn above (rows.length: below the last).
 * @returns {{ groupId: string|null, beforeId: string|null, into?: string, line: number }|null} */
export function dropAt(rows, { x, y, inset = 0, ids = [], group = false, root = null }) {
  if (!rows.length) return { groupId: root, beforeId: null, line: 0 };
  const last = rows.length - 1;
  let index = rows.findIndex((row) => y < row.bottom);
  if (index < 0) index = last;
  let row = rows[index];
  const after = (at) => {
    const next = rows.slice(at + 1).find((other) => other.groupId === rows[at].groupId);
    return next?.item.id ?? null;
  };
  // A group moves among the bar's pins only: over another's rows, around it.
  if (group && row.groupId && !root) {
    index = rows.findIndex((other) => other.item.id === row.groupId);
    const end = rows.findLastIndex((other) => other.groupId === row.groupId);
    const middle = (rows[index].top + rows[end].bottom) / 2;
    return y < middle ? { groupId: null, beforeId: rows[index].item.id, line: index } : { groupId: null, beforeId: after(index), line: end + 1 };
  }
  const part = Math.min(1, Math.max(0, (y - row.top) / (row.bottom - row.top || 1)));
  const isOpen = rows[index + 1]?.groupId === row.item.id;
  if (row.item.kind === "group" && !group && !ids.includes(row.item.id)) {
    if (part > 0.25 && (part < 0.75 || isOpen)) return isOpen && part >= 0.75
      ? { groupId: row.item.id, beforeId: rows[index + 1].item.id, line: index + 1 }
      : { groupId: row.item.id, beforeId: null, into: row.item.id, line: index };
  }
  if (part < 0.5) return { groupId: row.groupId ?? root, beforeId: row.item.id, line: index };
  if (isOpen) { // a group after an open one goes below all of it
    const end = rows.findLastIndex((other) => other.groupId === row.item.id);
    return { groupId: null, beforeId: after(index), line: end + 1 };
  }
  // Below the last of a group: still inside, or out to the bar further left.
  if (row.groupId && !root && after(index) === null && x < inset) {
    const parent = rows.findIndex((other) => other.item.id === row.groupId);
    return { groupId: null, beforeId: after(parent), line: index + 1 };
  }
  return { groupId: row.groupId ?? root, beforeId: after(index), line: index + 1 };
}
