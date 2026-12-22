/* The last couple of minutes of a reading, as a small filled line. */
const KEPT = 40;
const past = [];
/** Add a reading; the same one painted again is not another point. */
export function remember(stats) {
  if (!stats || stats === past.at(-1)) return;
  past.push(stats);
  if (past.length > KEPT) past.shift();
}

export const history = (pick) => past.map((stats) => Number(pick(stats)) || 0);

const W = 200;
const H = 34;
/** `top` is the value at the upper edge; without it the line fills the box. */
export function traceSvg(values, top) {
  const points = values.length > 1 ? values : [values[0] || 0, values[0] || 0];
  const max = top || Math.max(1, ...points) * 1.25;
  const step = W / (points.length - 1);
  const at = points.map((value, i) => `${(i * step).toFixed(1)} ${(H - 1 - Math.min(1, value / max) * (H - 4)).toFixed(1)}`);
  const line = `M${at.join(" L")}`;
  return `<svg class="trace" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true"><path class="trace-fill" d="${line} L${W} ${H} L0 ${H} Z"/><path class="trace-line" d="${line}"/></svg>`;
}
