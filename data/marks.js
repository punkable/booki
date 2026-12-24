/* The capybara of Booki, drawn once here: Settings, the icon, the installer,
   the logo and the pictures all take it from this file. 320 by 320. */
export const TAN = "#dfaa75", BROWN = "#b9875f", INK = "#302f35", POND = "#2f5548";
const fill = (colour, path) => `<path fill="${colour}" d="${path}"/>`;
const line = (wide, path) => `<path fill="none" stroke="${INK}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round" d="${path}"/>`;
const ear = (x, y, wide, tall, turn) => `<ellipse fill="${TAN}" cx="${x}" cy="${y}" rx="${wide}" ry="${tall}" transform="rotate(${turn} ${x} ${y})"/>`;
const bar = (y, tall) => `<rect fill="${BROWN}" x="4" y="${y}" width="312" height="${tall}" rx="${tall / 2}"/>`;

const side = [
  ear(82, 64, 30, 33, -28), ear(160, 46, 27, 29, 6),
  fill(TAN, "M16 194C16 132 50 84 100 62C158 42 222 38 262 62C282 74 296 88 304 104C312 121 316 140 316 160C316 206 288 236 248 236H232C260 258 274 286 278 314H136C66 314 16 264 16 194Z"),
  fill(BROWN, "M304 104C258 88 212 118 212 170C212 198 220 222 234 236H248C288 236 316 206 316 160C316 140 312 121 304 104Z"),
  line(12, "M138 128A28 28 0 0 1 194 128"), line(12, "M260 142L282 160L302 142M282 160C284 180 282 194 276 210"),
].join("");

export const marks = {
  // The one of always, in one piece.
  side,
  // Straight and round: the one for the smallest sizes.
  small: [
    fill(TAN, "M28 82V64A30 30 0 0 1 88 64V72H112V68A27 27 0 0 1 166 68V72H220A90 90 0 0 1 310 162V226A64 64 0 0 1 246 290H62A52 52 0 0 1 10 238V122C10 104 17 91 28 82Z"),
    fill(BROWN, "M210 290V188A60 60 0 0 1 270 128H303.3A90 90 0 0 1 310 162V226A64 64 0 0 1 246 290Z"),
    line(14, "M86 166A28 28 0 0 1 142 166"), line(14, "M242 170L264 190L286 170M264 190V240"),
  ].join(""),
  // Looking at you.
  front: [
    ear(66, 66, 31, 33, -16), ear(254, 66, 31, 33, 16),
    fill(TAN, "M16 178C16 92 74 44 160 44S304 92 304 178V234A52 52 0 0 1 252 286H68A52 52 0 0 1 16 234Z"),
    fill(BROWN, "M78 222A70 70 0 0 1 148 152H172A70 70 0 0 1 242 222V256A30 30 0 0 1 212 286H108A30 30 0 0 1 78 256Z"),
    line(12, "M38 146A13 13 0 0 1 64 146M256 146A13 13 0 0 1 282 146"), line(12, "M134 192L160 212L186 192M160 212V258"),
  ].join(""),
  // Behind the dock, as in the pond.
  dock: [
    ear(84, 90, 26, 28, -14), ear(236, 90, 26, 28, 14),
    fill(TAN, "M44 228V178C44 110 92 70 160 70S276 110 276 178V228Z"),
    fill(BROWN, "M102 228V212A58 58 0 0 1 218 212V228Z"),
    line(11, "M66 174A12 12 0 0 1 90 174M230 174A12 12 0 0 1 254 174"), line(11, "M139 186L160 202L181 186M160 202V218"),
    bar(224, 28),
  ].join(""),
  // Asleep on it.
  asleep: [
    ear(208, 90, 21, 22, 14),
    fill(TAN, "M36 226C10 186 14 88 106 86C146 86 176 96 212 96C258 97 290 112 302 142C312 172 306 206 288 226Z"),
    fill(BROWN, "M302 142C272 132 246 152 246 184C246 202 252 216 262 226H288C306 206 312 172 302 142Z"),
    line(10, "M206 142A15 15 0 0 0 236 142"), line(10, "M270 166L284 178L297 166M284 178C285 190 284 197 281 205"),
    bar(216, 42),
  ].join(""),
};

/** The icon of the program: the capybara on its tile. Small, the simple one. */
export const tile = (size = 256, ground = POND) => `<clipPath id="tile"><rect width="320" height="320" rx="${size > 40 ? 68 : 56}"/></clipPath><g clip-path="url(#tile)"><rect width="320" height="320" fill="${ground}"/><g transform="${size > 40 ? "translate(12 74) scale(.82)" : "translate(26 70) scale(.88)"}">${size > 40 ? marks.side : marks.small}</g></g>`;

/** Her pond, wide and low, with room for words on the left: for Settings.
    Direct2D reads it, so there are only plain shapes. She is in the last 640
    of it, by 200; it goes on to the left for as long as a window can be. */
export const POND_WIDE = 2240;
export function pond(dark) {
  const c = dark
    ? { sky: "#1f2a44", disc: "#f1dfb6", far: "#2f3f5c", mid: "#29405a", water: "#25495c", deep: "#1f3f52", low: "#193547", shine: "#5c8389", reed: "#0f1f2c", head: "#3b2c2a", fruit: "#d9943a", leaf: "#2d5546" }
    : { sky: "#f3e4cb", disc: "#e67f45", far: "#cfc79f", mid: "#94a67d", water: "#9cc3b6", deep: "#86b2a7", low: "#6f9f97", shine: "#d3e3d5", reed: "#33544b", head: "#7a4a2e", fruit: "#f2b035", leaf: "#3f6a4c" };
  const reed = (x, top, lean) => `<path fill="none" stroke="${c.reed}" stroke-width="2.5" stroke-linecap="round" d="M${x} 204Q${x} ${(204 + top) / 2} ${x + lean} ${top}"/><rect fill="${c.head}" x="${x + lean - 3}" y="${top - 6}" width="6" height="28" rx="3"/>`;
  const fruit = (x, y, r, under) => `<circle fill="${c.fruit}" cx="${x}" cy="${y}" r="${r}"/><path fill="${c.leaf}" d="M${x} ${y - r}q2-7 9-6q-2 7-9 6"/><rect fill="${under}" x="${x - r - 1}" y="${y + r * 0.5}" width="${2 * r + 2}" height="${r}"/><rect fill="${c.shine}" x="${x - r * 1.7}" y="${y + r * 0.5}" width="${r * 3.4}" height="2" rx="1"/>`;
  const waves = (y) => `M-1600 ${y}${Array.from({ length: 28 }, (_, n) => `Q${-1580 + n * 80} ${y - 4} ${-1560 + n * 80} ${y}T${-1520 + n * 80} ${y}`).join("")}V200H-1600Z`;
  return `<g transform="translate(1600 0)"><rect x="-1600" width="2240" height="200" fill="${c.sky}"/><circle fill="${c.disc}" cx="556" cy="66" r="32"/>
<path fill="${c.far}" d="M-1600 112C-1440 84 -1300 100 -1120 112S-820 96 -640 108S-340 120 -200 116S170 104 260 110S430 112 500 92S600 78 640 96V200H-1600Z"/><path fill="${c.mid}" d="M-1600 120C-1400 112 -1200 124 -960 122S-520 114 -300 122S120 122 300 124S520 104 640 118V200H-1600Z"/>
<path fill="${c.water}" d="${waves(130)}"/>
<g transform="translate(372 24) scale(.44)">${marks.side}</g>
<path fill="${c.shine}" d="M356 144Q440 134 524 144Q440 158 356 144Z"/><path fill="${c.deep}" d="${waves(150)}"/><path fill="${c.low}" d="${waves(178)}"/>
${fruit(540, 160, 8, c.deep)}${fruit(330, 164, 6, c.deep)}
<rect fill="${c.shine}" x="60" y="140" width="42" height="2" rx="1"/><rect fill="${c.shine}" x="210" y="164" width="34" height="2" rx="1"/><rect fill="${c.shine}" x="560" y="142" width="36" height="2" rx="1"/>
${reed(610, 60, 4)}${reed(622, 84, 10)}${reed(598, 98, -8)}</g>`;
}
