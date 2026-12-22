/* The "Spring" magnify motion: momentum carries it a little past its target
   and back. Fixed sub-steps keep it the same at every refresh rate. */
const STIFFNESS = 520;
const DAMPING = 24; // about half of critical: one visible bounce
const STEP = 1 / 240;

/** Advance `{ value, velocity }` towards `target` by `dt` seconds. */
export function springStep({ value, velocity }, target, dt) {
  for (let left = Math.min(dt, 0.1); left > 1e-6; left -= STEP) {
    const h = Math.min(left, STEP);
    velocity += (STIFFNESS * (target - value) - DAMPING * velocity) * h;
    value += velocity * h;
  }
  return { value, velocity };
}
