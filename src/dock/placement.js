/* Where a floating box goes relative to the bar.
 *
 * The dock puts five different things next to itself — the context menu, the
 * trash/coach popovers, the note editor, the update pill, the group flyout —
 * and every one of them had grown its own copy of the same arithmetic: sit on
 * the outward side of whatever edge the dock is anchored to, line up with a
 * point along the bar, and stay inside the window.
 *
 * They drifted, as copies do. The context menu was the only one that clamped
 * both axes, which is why a long menu near a corner used to be sliced while
 * the same situation was fine for a popover. The update pill clamps its
 * outward side but not the same way. Keeping one implementation is the point:
 * a placement fix now applies to all of them, and the rule is testable without
 * a browser.
 */

/** @param {string} edge */
export const isVerticalEdge = (edge) => edge === "left" || edge === "right";

/** @param {number} v @param {number} lo @param {number} hi */
const clamp = (v, lo, hi) => Math.min(Math.max(lo, v), Math.max(lo, hi));

/**
 * Position a box beside the bar.
 *
 * @param {object}  o
 * @param {{left:number, top:number, width:number, height:number}} o.bar Anchor rect — the dock,
 *                             or a single tile when the box belongs to one.
 * @param {{width:number, height:number}} o.box Size of the thing being placed.
 * @param {string}  o.edge     Which screen edge the dock is anchored to.
 * @param {{width:number, height:number}} o.viewport Window size.
 * @param {number|null} [o.along] Point along the bar's long axis to centre on
 *                             (a cursor position, say). Defaults to the bar's
 *                             own centre.
 * @param {number} [o.gap]     Space between bar and box.
 * @param {number} [o.pad]     Minimum space between box and window edge.
 * @param {{left:number, top:number, width:number, height:number} | null} [o.inside]
 *                             The whole dock: a box narrower than it stays
 *                             within its ends instead of overhanging them, as
 *                             a WinUI flyout stays within its anchor's span.
 * @returns {{left: number, top: number}}
 */
export function placeBesideBar({ bar, box, edge, viewport, along = null, gap = 10, pad = 16, inside = null }) {
  let minLeft = pad;
  let maxLeft = viewport.width - box.width - pad;
  let minTop = pad;
  let maxTop = viewport.height - box.height - pad;
  if (inside && !isVerticalEdge(edge) && box.width <= inside.width) {
    minLeft = Math.max(minLeft, inside.left);
    maxLeft = Math.min(maxLeft, inside.left + inside.width - box.width);
  }
  if (inside && isVerticalEdge(edge) && box.height <= inside.height) {
    minTop = Math.max(minTop, inside.top);
    maxTop = Math.min(maxTop, inside.top + inside.height - box.height);
  }

  if (isVerticalEdge(edge)) {
    const centre = along ?? bar.top + bar.height / 2;
    return {
      left: clamp(
        edge === "left" ? bar.left + bar.width + gap : bar.left - box.width - gap,
        pad,
        maxLeft
      ),
      top: clamp(centre - box.height / 2, minTop, maxTop),
    };
  }

  const centre = along ?? bar.left + bar.width / 2;
  return {
    left: clamp(centre - box.width / 2, minLeft, maxLeft),
    top: clamp(
      edge === "top" ? bar.top + bar.height + gap : bar.top - box.height - gap,
      pad,
      maxTop
    ),
  };
}

/** A menu for something inside an open panel: at the pointer, as Windows opens
 * it, turned to the other side when it would not fit.
 * @param {{x:number, y:number, box:{width:number, height:number}, viewport:{width:number, height:number}, pad?:number}} o
 * @returns {{left: number, top: number}} */
export function placeAtPoint({ x, y, box, viewport, pad = 16 }) {
  /** @param {number} at @param {number} size @param {number} room */
  const fit = (at, size, room) => clamp(at + size + pad <= room ? at : at - size, pad, room - size - pad);
  return { left: fit(x, box.width, viewport.width), top: fit(y, box.height, viewport.height) };
}

/* Where a box should appear to grow from. Scaling a menu out of the point that
   opened it — the cursor, the tile — keeps the link between trigger and
   content; scaling it out of its own centre reads as a box that arrived from
   nowhere. Clamped to the box so an origin outside it can't shear the animation. */
/** @param {{left:number, top:number, width:number, height:number}} box
 * @param {number} anchorX @param {number} anchorY */
export function transformOrigin(box, anchorX, anchorY) {
  return {
    x: clamp(anchorX - box.left, 0, box.width),
    y: clamp(anchorY - box.top, 0, box.height),
  };
}
