import assert from "node:assert/strict";
import test from "node:test";
import { acts, doing, drawn, poses, blend } from "../data/rig.js";

const whole = (svg, says) => {
  assert.ok(!/NaN|undefined|Infinity/.test(svg), says);
  for (const tag of ["g", "clipPath"]) assert.equal(svg.split(`<${tag}`).length, svg.split(`</${tag}>`).length, `${says}: ${tag}`);
  const names = [...svg.matchAll(/ id="([^"]+)"/g)].map((one) => one[1]);
  assert.equal(new Set(names).size, names.length, `${says}: a name twice`);
  for (const [, name] of svg.matchAll(/url\(#([^)]+)\)/g)) assert.ok(names.includes(name), `${says}: ${name} is not there`);
};

test("she is whole in every pose, and on her way from any to any", () => {
  for (const [from, a] of Object.entries(poses)) for (const [to, b] of Object.entries(poses)) for (const part of [0, 0.3, 0.5, 0.9, 1.1]) whole(drawn(blend(a, b, part)), `${from} to ${to}`);
});
test("she is whole at every moment of all she does", () => {
  for (const act of acts) for (let frame = 0; frame < 240; frame++) whole(drawn(doing(act, frame / 30)), `${act} ${frame}`);
});
test("nothing of hers jumps from one frame to the next", () => {
  for (const act of acts) for (let frame = 1; frame < 240; frame++) {
    const [before, now] = [doing(act, (frame - 1) / 60), doing(act, frame / 60)];
    for (const key of ["x", "y", "tilt", "headX", "headY", "lean"]) assert.ok(Math.abs(now[key] - before[key]) < 14, `${act} ${frame}: ${key}`);
    for (const key of ["handL", "handR"]) assert.ok(Math.hypot(now[key][0] - before[key][0], now[key][1] - before[key][1]) < 48, `${act} ${frame}: ${key}`);
  }
});
