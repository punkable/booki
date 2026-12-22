/* Where a dragged notch lands. Pointer positions are global, so everything is
   measured against the monitor it was dropped on, not the primary one. */

/** `area`: { x, y, w, h } of the monitor, in CSS px. */
export function nearestEdge({ x, y }, area) {
  const distance = {
    left: x - area.x,
    right: area.x + area.w - x,
    top: y - area.y,
    bottom: area.y + area.h - y,
  };
  return Object.keys(distance).reduce((best, edge) => (distance[edge] < distance[best] ? edge : best), "bottom");
}

/** Top-left corner of a `w` by `h` notch resting on `edge`. */
export function edgeSpot(edge, area, { w, h }, margin = 3) {
  const midX = area.x + (area.w - w) / 2;
  const midY = area.y + (area.h - h) / 2;
  if (edge === "top") return { x: midX, y: area.y + margin };
  if (edge === "left") return { x: area.x + margin, y: midY };
  if (edge === "right") return { x: area.x + area.w - w - margin, y: midY };
  return { x: midX, y: area.y + area.h - h - margin };
}
