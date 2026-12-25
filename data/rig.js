/* Booki whole, to be moved: the capybara of data/marks.js with a body, and
   everything of hers apart. A pose is a handful of numbers; `drawn` makes the
   picture of one, and `acts` are what she knows how to do, each a function of
   the time, so the same second gives the same picture everywhere. 400 by 560:
   she stands at 200, 528. */
import { TAN, BROWN, INK } from "./marks.js";

const CREAM = "#ecc696", SHADE = "#c58e5b", DARK = "#4a332b", TONGUE = "#e5836d", MOUTH = "#5b2b25", BLUSH = "#e88f66";
const { sin, cos, PI, abs, max, min, hypot, atan2, sqrt } = Math;
const n = (value) => +value.toFixed(2);
const mix = (a, b, part) => a + (b - a) * part;
const within = (value, low = 0, high = 1) => min(high, max(low, value));

/* ── The poses. Left and right are the left and right of the picture. ── */
export const rest = {
  // All of her: where, turned, and how squashed (1 is as she is).
  x: 0, y: 0, lean: 0, squash: 1,
  // The head: moved, tilted, and turned to a side or up and down (-1 to 1).
  headX: 0, headY: 0, tilt: 0, turn: 0, nod: 0,
  earL: 0, earR: 0,
  // Eyes: 0 shut, 1 open; glad is the arch of always; lid is how lazy.
  eyeL: 0, eyeR: 0, gladL: 1, gladR: 1, lid: 0, lookX: 0, lookY: 0,
  browL: 0, browR: 0, browTurnL: 0, browTurnR: 0,
  // The mouth: open, a smile to both sides, or to one of them; her two teeth.
  talk: 0, smile: 0, smirk: 0, teeth: 0, blush: 0,
  // Hands: where each one is, which way the elbow goes, and what they do.
  handL: [82, 432], handR: [318, 432], bowL: -0.6, bowR: 0.6, overL: 1, overR: 1, pointL: 0, pointR: 0, thumbL: 0, thumbR: 0,
  footL: [142, 520], footR: [258, 520], footTurnL: 0, footTurnR: 0, soles: 0,
  // What she wears: 0 away, 1 on. The bar she leans on: 2 is one that is there already.
  shades: 0, fruit: 0, bar: 0,
};
export const poses = {
  rest,
  hello: { handR: [394, 236], bowR: 0.55, overR: 0, tilt: 4, smile: 0.8, blush: 0.6 },
  smug: { handL: [116, 412], bowL: -1.35, handR: [382, 286], bowR: 0.3, pointR: 1, overR: 0, tilt: -6, turn: 0.35, eyeL: 1, eyeR: 1, gladL: 0, gladR: 0, lid: 0.5, lookX: 0.8, browR: 1, browTurnR: -14, browL: 0.15, browTurnL: 6, smirk: 1 },
  cool: { handL: [246, 370], handR: [154, 364], bowL: -1, bowR: 1, shades: 1, smirk: 0.8, tilt: 3, lean: -2, browL: 0, browR: 0 },
  thinks: { handL: [164, 290], bowL: -1.1, overL: 2, handR: [150, 398], bowR: 1, tilt: 7, turn: -0.25, nod: -0.4, eyeL: 1, eyeR: 1, gladL: 0, gladR: 0, lookX: 0.6, lookY: -1, browL: 0.7, browR: 0.35, browTurnL: -8 },
  jumps: { y: -46, handL: [18, 232], handR: [382, 232], bowL: -0.5, bowR: 0.5, overL: 0, overR: 0, footL: [122, 508], footR: [272, 520], footTurnL: 34, footTurnR: -12, talk: 1, teeth: 1, smile: 1, blush: 0.8, nod: -0.4, squash: 1.04 },
  leans: { y: 78, handL: [178, 404], handR: [318, 272], bowL: -1.5, bowR: -1.15, overL: 2, overR: 2, tilt: 9, headX: 6, headY: 4, eyeR: 1, gladR: 0, smirk: 0.7, bar: 1, lookX: -0.3 },
  bath: { handL: [156, 456], handR: [244, 456], bowL: -1.2, bowR: 1.2, footL: [92, 496], footR: [308, 496], soles: 1, gladL: 0, gladR: 0, fruit: 1, y: 14, headY: 8, blush: 0.7, smile: 0.4 },
  thumb: { handR: [362, 300], bowR: -0.9, overR: 2, thumbR: 1, handL: [116, 412], bowL: -1.35, tilt: -4, gladR: 1, eyeL: 1, gladL: 0, smile: 0.9, teeth: 0.6, talk: 0.35, blush: 0.5 },
  laughs: { handL: [150, 404], handR: [250, 404], bowL: -1.2, bowR: 1.2, nod: -0.8, talk: 0.9, teeth: 1, smile: 1, blush: 1, tilt: -3 },
  startled: { eyeL: 1, eyeR: 1, gladL: 0, gladR: 0, browL: 1.3, browR: 1.3, talk: 0.45, handL: [84, 330], handR: [316, 330], bowL: 0.8, bowR: -0.8, headY: -8, squash: 1.05 },
};
/** One pose on its way to another, or anything of them. */
export const blend = (from, to, part) => {
  const a = { ...rest, ...from }, b = { ...rest, ...to }, out = {};
  for (const key of Object.keys(rest)) out[key] = Array.isArray(a[key]) ? a[key].map((value, at) => mix(value, b[key][at], part)) : mix(a[key], b[key], part);
  // An arm is before the body or behind it, never half.
  for (const key of ["overL", "overR"]) out[key] = part < 0.35 ? a[key] : b[key];
  return out;
};

/* ── Drawing one. ── */
const fill = (colour, path, more = "") => `<path fill="${colour}" d="${path}"${more}/>`;
const line = (colour, wide, path, more = "") => `<path fill="none" stroke="${colour}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round" d="${path}"${more}/>`;
const UPPER = 66, LOWER = 62;

/** Shoulder, elbow and hand of an arm that is never longer than it is. */
const bones = ([sx, sy], [hx, hy], bow) => {
  const far = hypot(hx - sx, hy - sy) || 1, reach = min(far, (UPPER + LOWER) * 1.12);
  const [dx, dy] = [(hx - sx) / far, (hy - sy) / far];
  const along = (UPPER ** 2 - LOWER ** 2 + reach ** 2) / (2 * reach);
  const out = sqrt(max(60, UPPER ** 2 - along ** 2)) * bow;
  const hand = [sx + dx * reach, sy + dy * reach], elbow = [sx + dx * along - dy * out, sy + dy * along + dx * out];
  // The curve goes through the elbow: she is soft, there are no corners.
  const pull = [2 * elbow[0] - (sx + hand[0]) / 2, 2 * elbow[1] - (sy + hand[1]) / 2];
  return { hand, pull, turn: (atan2(hand[1] - pull[1], hand[0] - pull[0]) * 180) / PI };
};
const arm = (id, shoulder, hand, { bow, point, thumb, over, mirror }) => {
  const at = bones(shoulder, hand, -bow);
  const path = `M${shoulder.map(n)}Q${at.pull.map(n)} ${at.hand.map(n)}`;
  const flip = mirror ? -1 : 1;
  const paw = `<g transform="translate(${at.hand.map(n)}) rotate(${n(at.turn)}) scale(1 ${flip})">` +
    (thumb > 0.02 ? `<g transform="scale(1 ${flip}) rotate(${n(-at.turn)})">${line(BROWN, 20, `M0 -8V${n(-10 - 32 * thumb)}`)}</g>` : "") +
    fill(BROWN, "M-24 -25C-6 -30 26 -26 28 0S-6 30 -24 25C-14 10 -14 -10 -24 -25Z") +
    (point > 0.02 ? line(BROWN, 18, `M12 -11L${n(18 + 32 * point)} -11`) : "") +
    line(DARK, 6, point > 0.5 || thumb > 0.5 ? "M12 6L22 6M10 17L18 16" : "M13 -9L23 -8M13 7L23 6") + "</g>";
  // Its fold is seen on her, and only there.
  const fold = over ? `<g clip-path="url(#${id})">${line(SHADE, 62, path)}</g>` : "";
  return fold + line(over ? TAN : SHADE, 54, path) + (over ? "" : line(TAN, 54, path)) + paw;
};
const foot = ([x, y], turn, soles, mirror) => {
  const flip = mirror ? -1 : 1, tall = mix(21, 42, soles), wide = mix(41, 38, soles);
  return `<g transform="translate(${n(x)} ${n(y)}) rotate(${n(turn)}) scale(${flip} 1)"><rect fill="${BROWN}" x="${n(-wide)}" y="${n(-tall)}" width="${n(wide * 2)}" height="${n(tall * 2 - 6 * (1 - soles))}" rx="${n(min(wide, tall))}"/>` +
    line(DARK, 6.5, `M${n(mix(-20, -9, soles))} ${n(mix(1, -26, soles))}v9M${n(mix(-4, 8, soles))} ${n(mix(2, -26, soles))}v9`) + "</g>";
};
const eye = (x, y, open, glad, p, side) => {
  const shut = 1 - within(open);
  if (glad > 0.5) return line(INK, 12, `M${n(x - 14)} ${n(y + 6)}A14 14 0 0 1 ${n(x + 14)} ${n(y + 6)}`);
  if (shut > 0.9) return line(INK, 11, `M${n(x - 15)} ${n(y)}A16 13 0 0 0 ${n(x + 15)} ${n(y)}`);
  const tall = 17 * (1 - shut), [dx, dy] = [p.lookX * 5, p.lookY * 5], lid = p.lid * tall * 1.6, top = y - tall;
  const id = `${p.id}-e${side}`;
  return `<clipPath id="${id}"><rect x="${n(x - 26)}" y="${n(top + lid)}" width="52" height="60"/></clipPath><g clip-path="url(#${id})"><ellipse fill="${INK}" cx="${n(x + dx)}" cy="${n(y + dy)}" rx="16" ry="${n(tall)}"/><circle fill="#fff" cx="${n(x + dx + 5)}" cy="${n(y + dy - tall * 0.35 + lid * 0.45)}" r="${n(5 * (1 - shut))}"/></g>` +
    (p.lid > 0.05 ? line(INK, 9, `M${n(x + dx - 20)} ${n(top + lid)}H${n(x + dx + 20)}`) : "");
};
const mouth = (p) => {
  const nose = line(INK, 12, "M134 192L160 212L186 192");
  if (p.talk > 0.04) {
    const wide = mix(18, 33, max(p.smile, 0) * 0.8 + 0.2 * p.talk), deep = 7 + 35 * p.talk, y = 226, off = p.smirk * 8;
    const shape = `M${n(160 - wide + off)} ${y}Q${160 + off} ${n(y + 7 * p.smile)} ${n(160 + wide + off)} ${y}C${n(160 + wide + off)} ${n(y + deep * 0.8)} ${n(160 + wide * 0.5 + off)} ${n(y + deep)} ${160 + off} ${n(y + deep)}S${n(160 - wide + off)} ${n(y + deep * 0.8)} ${n(160 - wide + off)} ${y}Z`;
    const id = `${p.id}-m`;
    return nose + line(INK, 12, "M160 212V224") + `<clipPath id="${id}"><path d="${shape}"/></clipPath>` + `<path d="${shape}" fill="${MOUTH}" stroke="${INK}" stroke-width="7" stroke-linejoin="round"/>` +
      `<g clip-path="url(#${id})"><ellipse fill="${TONGUE}" cx="${160 + off}" cy="${n(y + deep)}" rx="${n(wide * 0.62)}" ry="${n(deep * 0.42)}"/>${p.teeth > 0.05 ? `<rect fill="#fff8ea" x="${n(147 + off)}" y="${y - 4}" width="12" height="${n(4 + 13 * p.teeth)}" rx="3"/><rect fill="#fff8ea" x="${n(161 + off)}" y="${y - 4}" width="12" height="${n(4 + 13 * p.teeth)}" rx="3"/>` : ""}</g>`;
  }
  const curve = max(abs(p.smile), abs(p.smirk)), stem = n(mix(258, 232, within(curve * 1.6)));
  if (curve < 0.04) return nose + line(INK, 12, `M160 212V${stem}`);
  const end = (side) => { const much = within(p.smile + p.smirk * side, -0.25, 1); return [n(160 + side * (12 + 24 * abs(much))), n(stem - 1 + 6 * abs(much) - 17 * max(0, much) ** 2)]; };
  const [l, r] = [end(-1), end(1)];
  return nose + line(INK, 12, `M160 212V${stem}M${l}Q${n((l[0] + 160) / 2)} ${n(stem + 9 * curve)} 160 ${stem}Q${n((r[0] + 160) / 2)} ${n(stem + 9 * curve)} ${r}`);
};
const head = (p) => {
  // Turned, what is nearer moves more: that is all the depth she needs.
  const t = p.turn, u = p.nod, near = [t * 24, u * 14], mid = [t * 15, u * 10], far = [t * -7, u * -7];
  const ear = (x, base, turn, lean) => `<g transform="translate(${n(far[0])} ${n(far[1])}) rotate(${n(turn)} ${x > 160 ? 236 : 84} 96)"><ellipse fill="${TAN}" cx="${x}" cy="66" rx="31" ry="33" transform="rotate(${base} ${x} 66)"/><ellipse fill="${BROWN}" cx="${n(x + lean)}" cy="67" rx="15" ry="17" transform="rotate(${base} ${x} 66)"/></g>`;
  const brow = (x, much, turn) => (much < 0.05 ? "" : line(INK, 9, `M${x - 16} 0Q${x} ${n(-7)} ${x + 16} 0`, ` opacity="${n(within(much * 3))}" transform="translate(0 ${n(122 - 14 * much)}) rotate(${n(turn)} ${x} 0)"`));
  const eyes = `<g transform="translate(${n(mid[0])} ${n(mid[1])})">${eye(54, 142, p.eyeL, p.gladL, p, "l")}${eye(266, 142, p.eyeR, p.gladR, p, "r")}${brow(54, p.browL, p.browTurnL)}${brow(266, p.browR, p.browTurnR)}</g>`;
  const cheeks = p.blush > 0.02 ? `<g fill="${BLUSH}" opacity="${n(p.blush * 0.55)}" transform="translate(${n(mid[0])} ${n(mid[1])})"><ellipse cx="48" cy="186" rx="20" ry="12"/><ellipse cx="272" cy="186" rx="20" ry="12"/></g>` : "";
  const muzzle = `<g transform="translate(${n(near[0])} ${n(near[1])})">${fill(BROWN, "M78 222A70 70 0 0 1 148 152H172A70 70 0 0 1 242 222V250A36 36 0 0 1 206 286H114A36 36 0 0 1 78 250Z")}${mouth(p)}</g>`;
  const shades = p.shades > 0.01 ? `<g opacity="${n(within(p.shades * 4))}" transform="translate(${n(mid[0])} ${n(mid[1] - 190 * (1 - p.shades))}) rotate(${n((1 - p.shades) * -16)} 160 140)">${fill("#23222a", "M8 112H312Q318 112 317 120L316 128Q312 130 308 130C304 172 286 186 244 184C206 182 194 166 188 138Q160 126 132 138C126 166 114 182 76 184C34 186 16 172 12 130Q6 130 4 126L3 120Q2 112 8 112Z")}<path fill="#fff" opacity=".2" d="M50 130H78L52 172Q40 168 34 158ZM92 130H102L72 174H62ZM224 130H252L226 172Q212 166 208 156ZM266 130H276L246 174H236Z"/></g>` : "";
  const fruit = p.fruit > 0.01 ? `<g opacity="${n(within(p.fruit * 5))}" transform="translate(${n(160 - t * 6)} ${n(18 - 200 * (1 - p.fruit) + u * -7)}) rotate(${n(-p.tilt * 0.55 + (1 - p.fruit) * 120)})"><ellipse fill="#f0932f" rx="37" ry="33"/>${line("#7a4a2e", 8, "M0 -30v-9")}${fill("#4f8a55", "M2 -38Q12 -62 42 -56Q34 -30 2 -38Z")}</g>` : "";
  return `<g transform="translate(${n(40 + p.headX)} ${n(p.headY)}) rotate(${n(p.tilt)} 160 262)">${ear(66, -16, p.earL, 5)}${ear(254, 16, p.earR, -5)}${fill(TAN, "M16 178C16 92 74 44 160 44S304 92 304 178V234A52 52 0 0 1 252 286H68A52 52 0 0 1 16 234Z")}${cheeks}${eyes}${muzzle}${shades}${fruit}</g>`;
};

/** She, in that pose: what goes inside an <svg viewBox="0 0 400 560">. `id`
    tells apart the ones that are on the same page. */
export function drawn(pose, id = "b") {
  const p = { ...rest, ...pose, id };
  const wide = 1 / sqrt(p.squash), sit = p.soles;
  const body = "M200 236C262 236 286 282 304 336C322 386 338 420 332 456C326 498 288 512 200 512S74 498 68 456C62 420 78 386 96 336C114 282 138 236 200 236Z";
  const left = arm(`${id}-b`, [118, 322], p.handL, { bow: p.bowL, point: p.pointL, thumb: p.thumbL, over: p.overL > 0, mirror: true });
  const right = arm(`${id}-b`, [282, 322], p.handR, { bow: p.bowR, point: p.pointR, thumb: p.thumbR, over: p.overR > 0, mirror: false });
  const leg = ([x, y], hip) => line(TAN, 62, `M${hip} 474L${n(x)} ${n(y - 18)}`);
  const feet = foot(p.footL, p.footTurnL, sit, false) + foot(p.footR, p.footTurnR, sit, true);
  const legs = sit > 0.5 || p.bar > 0.5 ? "" : leg(p.footL, 146) + leg(p.footR, 254) + feet;
  // An arm is behind her, on her, or before her face too.
  const at = (level) => (p.overL === level ? left : "") + (p.overR === level ? right : "");
  const place = `<g transform="translate(${n(200 + p.x)} ${n(528 + p.y)}) rotate(${n(p.lean)}) scale(${n(wide)} ${n(p.squash)}) translate(-200 -528)">`;
  const all = `${place}${at(0)}${legs}${fill(TAN, body)}${fill(CREAM, "M200 300C246 300 268 350 270 404C272 466 250 494 200 494S128 466 130 404C132 350 154 300 200 300Z")}${sit > 0.5 ? feet : ""}${at(1)}${head(p)}`;
  return `<clipPath id="${id}-b"><path d="${body}"/></clipPath>` + (p.bar > 0.5
    ? `<clipPath id="${id}-c"><rect x="-200" y="-400" width="800" height="${p.bar > 1.5 ? 866 : 890}"/></clipPath><g clip-path="url(#${id}-c)">${all}</g></g>${p.bar > 1.5 ? "" : `<rect fill="${BROWN}" x="-20" y="466" width="440" height="52" rx="26"/>`}${place}${at(2)}</g>`
    : `${all}${at(2)}</g>`);
}
export const picture = (pose, size = 400) => `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${n(size * 1.4)}" viewBox="0 0 400 560">${drawn(pose)}</svg>`;

/* ── How she moves. ── */
const soft = (part) => part * part * (3 - 2 * part);
/** There with a little too much, and back: nothing of hers stops dead. */
const bouncy = (part, much = 1.6) => 1 + (much + 1) * (part - 1) ** 3 + much * (part - 1) ** 2;
/** A pose after another: [when it begins, the pose, how long it takes, how]. */
const along = (track) => (t) => {
  let now = track[0][1];
  for (const [at, pose, long = 0.4, how = bouncy] of track.slice(1)) if (t > at) now = blend(now, pose, t >= at + long ? 1 : how((t - at) / long));
  return { ...rest, ...now };
};
const nudge = (pose, more) => { const out = { ...rest, ...pose }; for (const [key, value] of Object.entries(more)) out[key] = Array.isArray(value) ? out[key].map((one, at) => one + value[at]) : out[key] + value; return out; };
const lids = (t) => { const at = (when) => within(abs((t % 4.1) - when) / 0.07); return min(at(1.3), at(3.2), at(3.45)); };
const { hello, smug, cool, thinks, jumps, leans, bath, thumb, laughs, startled } = poses;

const moves = {
  rest: () => rest,
  hello: (t) => { const p = along([[0, rest], [0.05, hello, 0.45]])(t), w = within(t * 3 - 0.8); return nudge(p, { handR: [sin(t * 13) * 17 * w, abs(cos(t * 13)) * -4 * w], tilt: sin(t * 6.5) * 2.5 }); },
  smug: (t) => nudge(along([[0, rest], [0.05, { ...smug, handR: rest.handR, pointR: 0, overR: 1, browR: 0, browTurnR: 0, smirk: 0.3 }, 0.35], [0.45, smug, 0.4]])(t), { browR: max(0, sin(t * 7)) * 0.7 * within((t - 0.9) * 4), handR: [sin(t * 8) * 6 * within((t - 0.8) * 3), 0] }),
  cool: (t) => nudge(along([[0, rest], [0, { ...rest, lookY: -1, eyeL: 1, eyeR: 1, gladL: 0, gladR: 0, nod: -0.5 }, 0.2, soft], [0.25, { ...cool, handL: rest.handL, handR: rest.handR, nod: 0.6, smirk: 0 }, 0.3, soft], [0.62, cool, 0.4]])(t), { nod: sin(t * 7) * 0.32 * within((t - 1.1) * 3), squash: sin(t * 14) * 0.008 * within((t - 1.1) * 3) }),
  thinks: (t) => nudge(along([[0, rest], [0.05, thinks, 0.5]])(t), { lookX: sin(t * 1.9) * 0.8, tilt: sin(t * 1.4) * 2.5, handL: [0, max(0, sin(t * 9)) * -5], browL: sin(t * 2.3) * 0.25 }),
  jumps: (t) => { const round = 0.78, part = (t % round) / round, up = part < 0.2 ? 0 : sin(((part - 0.2) / 0.8) * PI), low = part < 0.2 ? sin((part / 0.2) * PI) : 0; const p = blend(blend(rest, { ...rest, handL: [70, 440], handR: [330, 440], talk: 0.5, teeth: 1, smile: 1, blush: 0.8 }, within(t * 6)), jumps, up); return { ...p, y: -92 * up, squash: 1 - 0.13 * low + 0.05 * up, headY: 10 * low + 6 * up, tilt: sin(t * 4) * 4 * up }; },
  leans: (t) => nudge(leans, { tilt: sin(t * 1.3) * 2, headY: sin(t * 2.2) * 2, lookX: sin(t * 0.9) * 0.6, handL: [max(0, sin(t * 11)) * 4, max(0, sin(t * 11)) * -4] }),
  bath: (t) => nudge(along([[0, { ...bath, fruit: 0 }], [0.15, bath, 0.5]])(t), { headY: sin(t * 2) * 3, tilt: sin(t * 1.2) * 2.2, footTurnL: sin(t * 3) * 7, footTurnR: sin(t * 3 + 1) * 7 }),
  thumb: (t) => nudge(along([[0, rest], [0.05, { ...thumb, thumbR: 0, handR: [300, 392], talk: 0 }, 0.25, soft], [0.3, thumb, 0.4]])(t), { handR: [0, abs(sin(t * 5)) * -5] }),
  laughs: (t) => nudge(along([[0, rest], [0, laughs, 0.3]])(t), { headY: abs(sin(t * 11)) * -8, squash: sin(t * 22) * 0.014, talk: sin(t * 22) * 0.1, handL: [0, sin(t * 22) * 3], handR: [0, sin(t * 22) * 3] }),
  startled: (t) => along([[0, rest], [0, startled, 0.22]])(t),
  // Her dance: hips to a side, shoulders to the other, and she knows it.
  dance: (t) => { const beat = t * 2 * PI * 1.05, side = sin(beat), hop = abs(cos(beat)); return { ...rest, x: side * 10, lean: side * -4, headX: side * 9, tilt: side * 9, turn: side * 0.3, squash: 1 - hop * 0.035, handL: [mix(84, 44, within(side)), mix(390, 252, within(side))], handR: [mix(316, 356, within(-side)), mix(390, 252, within(-side))], bowL: -0.9, bowR: 0.9, eyeL: 1, eyeR: 1, gladL: side > 0 ? 1 : 0, gladR: side > 0 ? 0 : 1, lid: 0.45, smirk: side, browR: within(side), browL: within(-side), blush: 0.4, footL: [142, 520 - within(-side) * 12], footR: [258, 520 - within(side) * 12] }; },
};
export const acts = Object.keys(moves);

/** She, doing that, at that second. What hangs from her comes a little late. */
export function doing(act, t) {
  const p = { ...rest, ...moves[act](max(0, t)) }, before = { ...rest, ...moves[act](max(0, t - 0.07)) };
  const swings = (p.tilt - before.tilt) * 1.6 + (p.headX - before.headX), falls = (p.y - before.y) * 0.5 + (p.headY - before.headY) * 0.9;
  const flick = max(0, sin(t * 1.9)) ** 24 * 14;
  p.earL += within(-swings - falls - flick, -26, 26); p.earR += within(-swings + falls + flick * (sin(t * 0.7) > 0 ? 1 : 0), -26, 26);
  p.squash += sin(t * 2.6) * 0.006; p.headY += sin(t * 2.6 - 0.5) * 1.6;
  if (p.gladL < 0.5) p.eyeL *= lids(t);
  if (p.gladR < 0.5) p.eyeR *= lids(t);
  return p;
}
