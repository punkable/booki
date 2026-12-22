/** "3:07", or "1:02:09" from an hour on. */
export function clockTime(ms) {
  const total = Math.max(0, Math.floor(Number(ms) / 1000) || 0);
  const [h, m, s] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60];
  const two = (value) => String(value).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}
