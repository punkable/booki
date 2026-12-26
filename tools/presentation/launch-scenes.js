/*ART*/
/* What is seen in each moment. Time is that of the voice: `keys` tells, for a
   moment of it, which one of the footage is seen, or where the camera is. */
const PACE = 1.04;
const INK = "#302f35", SUN = "#e67f45", SAND = "#f3e4cb", FUR = "#dfaa75", REED = "#33544b", LEAF = "#3f6a4c";
const keys = (t, all, how = ease) => {
  if (t <= all[0][0]) return all[0].slice(1);
  for (let n = 1; n < all.length; n++) if (t < all[n][0]) {
    const u = how(lin(t, all[n - 1][0], all[n][0]));
    return all[n].slice(1).map((v, i) => mix(all[n - 1][i + 1], v, u));
  }
  return all[all.length - 1].slice(1);
};
const flat = (u) => u;
const pick = (wide, tall) => (TALL ? tall : wide);
const place = (h, x, y) => { h.style.left = x + "px"; h.style.top = y + "px"; };
const middle = (h, y) => { h.style.left = 0; h.style.width = W + "px"; h.style.textAlign = "center"; h.style.top = y + "px"; };

/* ── She lives in every pond: she breathes, blinks, and keeps the mandarin that fell on her. ── */
const svg = (inside, more = "") => el(`<svg width="1920" height="1080" viewBox="0 0 1920 1080" style="position:absolute;inset:0;${more}">${inside}</svg>`);
const bather = (tone) => {
  const [ear1, ear2, ...rest] = ART.side.split(/(?=<ellipse|<path)/), body = rest.slice(0, 2).join(""), eye = rest[2], nose = rest.slice(3).join("");
  const shine = tone === "day" ? "#e6eedc" : "#7fa3a6", id = `up${tone}${Math.random().toString(36).slice(2, 7)}`;
  const s = svg(`<defs><clipPath id="${id}"><path d="M640 0 H1330 V706 q-85 9 -170 0 t-170 0 t-170 0 t-180 0Z"/></clipPath><clipPath id="${id}b"><rect x="700" y="0" width="560" height="760"/></clipPath></defs>
    <image href="${ART.bare[tone]}" width="1920" height="1080" clip-path="url(#${id}b)"/>
    <ellipse class="r1" cx="985" cy="712" rx="262" ry="25" fill="${shine}" opacity=".5"/><ellipse class="r2" cx="985" cy="712" rx="262" ry="25" fill="none" stroke="${shine}" stroke-width="5" opacity="0"/>
    <path d="M768 736 q110 22 215 14 M1010 752 q100 0 190 -26" stroke="${shine}" stroke-width="5" fill="none" stroke-linecap="round" opacity=".7"/><g class="drops"></g><g class="arms"></g>
    <g clip-path="url(#${id})"><g class="her"><svg x="790" y="352" width="400" height="400" viewBox="0 0 320 320" overflow="visible"><g class="e1">${ear1}</g><g class="e2">${ear2}</g>${body}<g class="eye">${eye}</g>${nose}</svg></g></g>
    <g class="fruit"><circle r="29" fill="#f2b035"/><path d="M0 -26 q6 -23 32 -20 q-6 23 -32 20" fill="#3f6a4c"/></g>`);
  const get = (c) => s.querySelector("." + c);
  const arms = [0, 1].map(() => { const g = document.createElementNS("http://www.w3.org/2000/svg", "g"); g.innerHTML = `<path fill="none" stroke="#cf9862" stroke-width="58" stroke-linecap="round"/><ellipse class="wet" rx="58" ry="11" fill="${shine}" opacity=".75"/>`; get("arms").append(g); return g; });
  /* A paw out of the water: from where it comes, how far up, and how it sways. */
  s.paw = (n, x, up, sway = 0) => { const g = arms[n], out = n ? 1 : -1; g.style.display = up > 0.02 ? "" : "none"; g.firstChild.setAttribute("d", `M${x} 742 Q${x + out * 74} ${mix(760, 690, up)} ${x + out * 92 + sway} ${mix(790, 548, up)}`); g.lastChild.style.display = "none"; g.style.clipPath = "path('M0 0H1920V708H0Z')"; };
  const drops = [...Array(11)].map((_, n) => { const c = document.createElementNS("http://www.w3.org/2000/svg", "circle"); c.setAttribute("fill", shine); get("drops").append(c); return { c, x: 985 + (n - 5) * 48, v: 330 + ((n * 137) % 170), s: (n - 5) * 26, r: 5 + ((n * 53) % 8) }; });
  /* How far down she is, and where the mandarin is over her head. */
  s.live = (t, down = 0, fall = 0) => {
    const nod = Math.sin(t * 2.4) * 3.2, lean = Math.sin(t * 1.3) * 1.4, hit = Math.exp(-Math.max(0, t - 2.02) * 7) * Math.sin(Math.max(0, t - 2.02) * 26) * 9;
    get("her").setAttribute("transform", `translate(0 ${down + nod + hit}) rotate(${lean} 985 720)`);
    const blink = [1.35, 2.1, 4.2, 5.9, 7.6, 9.3, 9.6, 11.9, 13.9].some((at) => Math.abs(t - at) < 0.07) ? 0.18 : 1;
    get("eye").setAttribute("transform", `translate(0 ${118 * (1 - blink)}) scale(1 ${blink})`);
    const flick = (at) => Math.exp(-Math.max(0, t - at) * 6) * Math.sin(Math.max(0, t - at) * 30) * (t > at ? 14 : 0);
    get("e1").setAttribute("transform", `rotate(${flick(1.2) + flick(4.4) + flick(9.0) + flick(13.95)} 92 92)`);
    get("e2").setAttribute("transform", `rotate(${-flick(1.3) - flick(4.5) - flick(7.3) - flick(13.95)} 160 74)`);
    get("fruit").setAttribute("transform", `translate(${952 + lean * 6} ${372 + nod + hit + down - fall}) rotate(${lean * 3 - fall * 0.3})`);
    s.paw(0, 862, 0); s.paw(1, 1120, 0);
    get("fruit").setAttribute("opacity", t > 1.5 ? 1 : 0);
  };
  s.splash = (t) => {
    const ring = lin(t, 0.18, 1.5);
    get("r1").setAttribute("opacity", 0.5 * lin(t, 0.15, 0.5));
    get("r2").setAttribute("rx", 262 + 260 * out3(ring)); get("r2").setAttribute("ry", 25 + 25 * out3(ring)); get("r2").setAttribute("opacity", 0.8 * (1 - ring) * (t > 0.18 ? 1 : 0));
    for (const d of drops) { const u = t - 0.2, h = d.v * u * 2 - 900 * u * u; d.c.setAttribute("cx", d.x + d.s * u * 3); d.c.setAttribute("cy", 706 - h); d.c.setAttribute("r", u > 0 && h > 0 ? d.r : 0); }
  };
  return s;
};

/* ── 1. She comes up, and says who she is. ── */
const hello = el(`<div class="all"><div class="world"><img class="shot" src="${ART.bare.day}"></div></div>`), her1 = bather("day");
hello.querySelector(".world").append(her1); a.append(hello);
const meet = words("Meet Booki", pick(168, 150)), calm = words("the calm dock for Windows", pick(76, 66));
[meet, calm].forEach((h) => { h.style.color = REED; hello.append(h); });

/* ── 2–4. What was filmed. ── */
const day = scene("dock"), night = scene("notch"), magic = scene("magic");
const patch = { dock: ART.day, notch: ART.night, magic: ART.day };
for (const s of [day, night, magic]) { const p = s.querySelector(".patch"); p.style.background = `url(${patch[s.name]}) -1688px -940px`; }
/* ── She, whole (data/rig.js): how tall, and where her feet are. She may stand
   behind something: what is under `edge` of her world is not seen. ── */
let stars = 0;
/** One thing she does and then another, each with its own time. */
const blendAct = (from, to, t1, t2, part) => (part <= 0 ? RIG.doing(from, t1) : part >= 1 ? RIG.doing(to, t2) : RIG.blend(RIG.doing(from, t1), RIG.doing(to, t2), part));
const star = (world, tall, edge) => {
  const id = `s${stars++}`, k = tall / 528, s = el(`<div style="position:absolute;inset:0;pointer-events:none"><svg width="1920" height="1400" viewBox="0 0 1920 1400" style="position:absolute;left:0;top:0;overflow:visible">${edge ? `<clipPath id="${id}w"><rect x="-900" y="-900" width="3900" height="${900 + edge}"/></clipPath>` : ""}<g${edge ? ` clip-path="url(#${id}w)"` : ""}><g class="her"></g></g></svg></div>`), g = s.querySelector(".her");
  world.append(s);
  /* A pose at a place; `flip` has her look the other way. */
  s.at = (pose, x, foot, { flip = false, turn = 0, size = 1 } = {}) => { s.style.display = ""; g.setAttribute("transform", `translate(${x} ${foot}) rotate(${turn}) scale(${(flip ? -1 : 1) * k * size} ${k * size}) translate(-200 -528)`); g.innerHTML = RIG.drawn(pose, id); };
  s.gone = () => { s.style.display = "none"; };
  return s;
};

/* The top of the dock in the footage: she leans on it, or stands behind. */
const DOCK = 948;
const host = star(day.world, 430), guard = star(night.world, pick(450, 330), TALL ? 0 : DOCK + 4), helper = star(magic.world, 470, DOCK + 2);
const ripples = svg(`<ellipse cx="0" cy="0" rx="190" ry="17" fill="#7fa3a6" opacity=".5"/>`, "overflow:visible"); night.world.insertBefore(ripples, guard);
/* While the widgets are told she is in the water at the end of the dock, and hides none of them. */
const swims = star(day.world, 400, DOCK + 4), rings = svg(`<ellipse cx="0" cy="0" rx="165" ry="15" fill="#d3e6da" opacity=".7"/>`, "overflow:visible"); day.world.insertBefore(rings, swims);
/* A tag tells what a thing of the footage is: it grows out of it on a stem. */
const tag = (world, glyph, says, [x, foot], up, colour, size, lies = -50) => {
  const s = el(`<div style="position:absolute;left:${x}px;top:${foot}px;width:0;height:0"><i style="position:absolute;left:-1.5px;bottom:0;width:3px;background:${colour};border-radius:2px;transform-origin:50% 100%"></i><i style="position:absolute;left:-5px;top:-5px;width:10px;height:10px;border-radius:9px;background:${colour}"></i>
    <div style="position:absolute;left:0;bottom:${up}px;transform-origin:50% 100%;display:flex;align-items:center;gap:${size * 0.4}px;background:${INK};color:${SAND};border-radius:99px;padding:${size * 0.3}px ${size * 0.72}px ${size * 0.3}px ${size * 0.3}px;font-size:${size}px;font-weight:650;letter-spacing:-.015em;white-space:nowrap;box-shadow:0 8px 20px #0004"><span style="display:grid;place-items:center;width:${size * 1.45}px;height:${size * 1.45}px;border-radius:99px;background:${colour};color:#fff">${ART.glyphs[glyph].replace("<svg ", `<svg width="${size}" height="${size}" `)}</span>${says}</div></div>`);
  world.append(s); const [stem, dot, chip] = s.children;
  s.at = (t, from, gone) => { const u = lin(t, from, from + 0.3), g = 1 - ease(lin(t, gone, gone + 0.16)); stem.style.height = up * out3(u) * g + "px"; dot.style.scale = back(u) * g; chip.style.transform = `translate(${lies}%, ${(1 - out3(u)) * up}px) scale(${Math.max(0, back(lin(t, from + 0.06, from + 0.36))) * g})`; chip.style.opacity = g; };
  return s;
};
const things = [["clock", "Time", 800, 58, "#5b8def"], ["cloud", "Weather", 919, 122, "#4aa3c7"], ["cpu", "Your PC", 1064, 58, "#8764b8"], ["music", "Music", 1236, 122, "#e3008c"], ["note", "Notes", 1416, 58, "#c98a00"], ["timer", "Focus", 1557, 122, "#e67f45"]]
  .map(([g, n, x, up, c]) => tag(day.world, ART.glyphs[g] ? g : "clock", n, [x, 950], up, c, 25));
/* They come out of the notch as a fan. */
const tells = [["timer", "Focus timer", 884, 40, "#e67f45", -86], ["music", "Music", 922, 86, "#e3008c", -84], ["bell", "Reminders", 960, 132, "#5b8def", -50], ["download", "Downloads", 998, 86, "#2f9e6b", -16], ["battery", "Battery", 1036, 40, "#c98a00", -14]]
  .map(([g, n, x, up, c, lies]) => tag(night.world, ART.glyphs[g] ? g : "clock", n, [x, 966], up, c, 17, lies));
/* Somebody's work, that wants the room. */
const work = el(`<div style="position:absolute;left:${pick(500, 560)}px;top:${pick(470, 572)}px;width:800px;border-radius:16px;background:#fbf6ea;overflow:hidden;box-shadow:0 30px 70px #0009;transform-origin:50% 100%"><div style="height:44px;background:#efe5cf;display:flex;align-items:center;gap:8px;padding:0 18px"><i style="width:12px;height:12px;border-radius:9px;background:${SUN}"></i><i style="width:12px;height:12px;border-radius:9px;background:#f2b035"></i><i style="width:12px;height:12px;border-radius:9px;background:#94a67d"></i></div><div class="lines" style="padding:26px 34px"></div></div>`);
const lines = [...Array(11)].map((_, n) => { const l = el(`<i style="display:block;height:${n ? 12 : 26}px;margin-bottom:${n ? 17 : 26}px;border-radius:9px;background:${n ? (n % 4 === 3 ? "#e8b48c" : "#d8ccb2") : REED}"></i>`); work.querySelector(".lines").append(l); return { l, w: n ? [92, 78, 86, 44, 90, 70, 82, 50, 88, 64][n - 1] : 46 }; });
night.world.append(work);

/* On a sign: it is read over anything. */
const label = (text, size, ink = SAND, on = REED) => {
  const s = el(`<div class="sign" style="background:${on};padding:${size * 0.2}px ${size * 0.42}px ${size * 0.25}px"></div>`), h = words(text, size);
  h.style.color = ink; s.append(h); s.style.transformOrigin = "50% 100%"; return s;
};
/* It opens when its first word is said, and shuts after the last one. */
const sign = (s, t, at, gone) => {
  const u = back(lin(t, at[0] - 0.12, at[0] + 0.2)), g = ease(lin(t, gone, gone + 0.2));
  s.style.opacity = Math.min(lin(t, at[0] - 0.12, at[0]), 1 - g); s.style.scale = (0.7 + 0.3 * u) * (1 - 0.15 * g);
  say(s.firstChild, t, at, 99);
};
const hang = (s, y, x) => { s.style.top = y + "px"; if (x === undefined) { s.style.left = "50%"; s.style.translate = "-50% 0"; } else s.style.left = x + "px"; };
const big = pick(116, 112), apps = label("Apps", big), folders = label("Folders", big), live = label("Live widgets", big);
[apps, folders, live].forEach((h) => day.append(h));
const aside = label("Steps aside", big, INK, SAND), posted = label("Keeps you posted", pick(116, 100), INK, SAND);
[aside, posted].forEach((h) => night.append(h));
const mess = label("Dock’s a mess?", pick(116, 104)), ask = label("Just ask.", big), right = label("Done.", big, SAND, SUN);
[mess, ask, right].forEach((h) => magic.append(h));

/* ── 5. What it is made of, and whose it is. ── */
const rust = el(`<div class="all" style="background:${SUN}"></div>`), hundred = words("100% Rust", pick(300, 208));
hundred.style.color = SAND; rust.append(hundred);
const light = words("no browser inside", pick(64, 56)); light.style.color = "#5a2a12"; rust.append(light);
const waves = [...Array(4)].map(() => { const w = el(`<div style="position:absolute;left:50%;top:50%;width:200px;height:200px;margin:-100px;border-radius:50%;border:3px solid #fff3"></div>`); rust.prepend(w); return w; });
const cheer = star(rust, pick(600, 660));
a.append(rust);
const open = el(`<div class="all" style="background:${SAND}"></div>`);
const cards = ART.mock.map((src) => { const c = el(`<div style="position:absolute;width:${pick(620, 560)}px;border-radius:28px;overflow:hidden;box-shadow:0 30px 60px #302f3530"><img src="${src}" style="width:100%;display:block"></div>`); open.append(c); return c; });
const free = words("Free & open source", pick(150, 118)); free.style.color = INK; open.append(free);
a.append(open);
const likes = star(open, pick(430, 470));

/* ── 6. Take it easy. ── */
const bye = el(`<div class="all" style="background:${SAND}"></div>`), wide = pick(860, 800), high = wide * 380 / 1820, cut = wide * 0.34;
const half = (from, long) => { const h = el(`<div style="position:absolute;overflow:hidden;height:${high * 1.1}px;width:${long}px;left:${(W - wide) / 2 + from}px;top:${pick(330, 450)}px"><img src="${ART.logo}" style="position:absolute;width:${wide}px;left:${-from}px"></div>`); bye.append(h); h.art = h.firstChild; return h; };
/* The one of the logo is she: she comes up from behind the edge, and waves. */
const step = (wide * 0.323) / 312, [ears, hears, skull, muzzle, eyes, nose, edge] = ART.dock.split(/(?=<ellipse|<path|<rect)/);
const face = el(`<svg viewBox="0 -140 320 400" style="position:absolute;overflow:visible;width:${320 * step}px;left:${(W - wide) / 2 - 4 * step}px;top:${pick(330, 450) + high / 2 - 157 * step - 140 * step}px"><clipPath id="edge"><rect x="-200" y="-400" width="720" height="636"/></clipPath><g clip-path="url(#edge)"><path class="arm" fill="none" stroke="#cf9862" stroke-width="40" stroke-linecap="round"/><g class="up"><g class="e1">${ears}</g><g class="e2">${hears}</g>${skull}${muzzle}<g class="eyes">${eyes}</g>${nose}<g class="fruit"><circle r="24" fill="#f2b035"/><path d="M0 -21 q5 -19 27 -16 q-5 19 -27 16" fill="${LEAF}"/></g></g></g>${edge}</svg>`);
bye.append(face); const name = half(cut, wide - cut);
a.append(bye);
const easy = words("Take it easy.", pick(92, 84)); easy.style.color = REED; bye.append(easy);
const link = el(`<div class="tag" style="padding:18px 34px;background:${INK};color:${SAND};font-size:${pick(38, 38)}px;white-space:nowrap">github.com/punkable/booki</div>`); bye.append(link);

const all = { hello, day, night, magic, rust, open, bye };
const only = (...names) => { for (const [name, s] of Object.entries(all)) s.style.visibility = names.includes(name) ? "visible" : "hidden"; };
/* One scene over another through a drop that grows, with two more before it. */
const leads = new Map(Object.values(all).map((s) => { const two = [SUN, "#f2b035"].map((c) => { const d = el(`<div style="position:absolute;inset:0;background:${c}"></div>`); s.before(d); return d; }); return [s, two]; }));
const drop = (s, t, at, x, y, long = 0.42) => {
  const far = Math.hypot(W, H), wave = (d, from) => { const u = lin(t, from, from + long); d.style.clipPath = u >= 1 ? "none" : `circle(${far * ease(u)}px at ${x}px ${y}px)`; return u; };
  leads.get(s).forEach((d, n) => { wave(d, at - 0.1 + n * 0.05); d.style.visibility = t < at + long ? "visible" : "hidden"; }); wave(s, at);
};
const still = () => { for (const two of leads.values()) for (const d of two) d.style.visibility = "hidden"; };
let waits = [];
const shot = (img, name, at) => {
  const n = Math.max(1, Math.min(MARKS[name].frames, Math.round(at * 60) + 1)), src = `${ART.shots}/${name}/${String(n).padStart(5, "0")}.jpg`;
  if (img.dataset.src !== src) { img.dataset.src = src; img.src = src; waits.push(img.decode()); }
};

window.seek = async (now) => {
  waits = []; still();
  const t = now * PACE;
  /* 1 */
  if (t < 3.6) {
    only("hello", ...(t > 3.12 ? ["day"] : []));
    const world = hello.querySelector(".world"), u = lin(t, 0.12, 0.85), fall = t < 2.02 ? 900 * (1 - lin(t, 1.5, 2.02) ** 2) : 0;
    her1.splash(t); her1.live(t, mix(400, 0, u >= 1 ? 1 : back(u)), fall);
    her1.paw(0, 862, out3(lin(t, 0.75, 1.05)) * (1 - ease(lin(t, 2.75, 3.05))), Math.sin(t * 13) * 30);
    const [x, yy, z] = keys(t, pick([[0, 985, 470, 1.5], [1.15, 960, 430, 1.12], [3.0, 960, 540, 1]], [[0, 985, 500, 1.7], [1.15, 985, 440, 1.36], [3.0, 985, 540, 1.25]]));
    look(world, x, yy, z);
    if (TALL) { middle(meet, 96); middle(calm, 262); } else { place(meet, 120, 84); place(calm, 128, 262); }
    say(meet, t, [0.16, 0.56], 2.95); say(calm, t, [1.28, 1.44, 1.96, 2.16, 2.32], 3.0);
  }
  /* 2 */
  if (t > 3.1 && t < 7.1) {
    if (t >= 3.6) only("day", ...(t > 6.62 ? ["night"] : []));
    day.style.clipPath = "none"; day.style.opacity = lin(t, 3.12, 3.3);
    const m = MARKS.dock, o = m.off;
    shot(day.shot, "dock", keys(t, [[3.1, o + m.sweep - 0.75], [3.95, o + m.sweep + 0.95], [4.0, o + m.group - 0.12], [5.1, o + m.group + 0.98], [7.1, o + m.group + 1.5]], flat)[0]);
    const [x, y, z] = keys(t, pick([[3.1, 960, 540, 1], [3.8, 700, 800, 1.62], [4.7, 700, 790, 1.62], [5.35, 1230, 800, 1.62], [7.1, 1270, 800, 1.68]], [[3.1, 985, 540, 1.25], [3.8, 625, 740, 1.5], [4.7, 625, 735, 1.5], [5.4, 1080, 740, 1.72], [7.1, 1390, 740, 1.72]]));
    look(day.world, x, y, z);
    hang(apps, pick(96, 130), pick(110)); hang(folders, pick(96, 130), pick(110)); hang(live, pick(96, 130), pick(1010));
    { const up = back(lin(t, 3.2, 3.6)), here = lin(t, 3.2, 3.6) > 0.6 ? 2 : 1, seen = keys(t, [[3.6, -0.9], [4.3, -0.9], [4.7, 0.9], [7, 0.9]])[0], p = RIG.doing("leans", t);
      host.at({ ...p, bar: 2, y: 78 + 420 * (1 - up) + 520 * ease(lin(t, 4.42, 4.74)), overL: here, overR: here, lookX: seen, turn: seen * 0.3, gladL: 0, eyeL: p.eyeR, browR: out3(lin(t, 4.45, 4.6)) * (1 - lin(t, 5.4, 5.6)), browTurnR: -10 }, pick(1010, 860), DOCK + 62 * 430 / 528); }
    { const up = TALL ? 0 : back(lin(t, 4.95, 5.35)); swims.at(RIG.doing("thumb", t - 5.1), 1722, DOCK + 92 + 440 * (1 - up)); rings.style.opacity = up; rings.style.transform = `translate(1722px, ${DOCK + 3}px)`; }
    things.forEach((one, n) => one.at(t, 4.62 + n * 0.17, 6.5));
    sign(apps, t, [3.36], 3.7); sign(folders, t, [3.84], 4.34); sign(live, t, [4.5, 4.96], 6.6);
  }
  /* 3 */
  if (t > 6.6 && t < 10.5) {
    if (t >= 7.1) only("night", ...(t > 10.02 ? ["magic"] : []));
    drop(night, t, 6.62, W / 2, H * 0.92);
    const m = MARKS.notch, o = m.off;
    shot(night.shot, "notch", keys(t, [[6.6, o + m.leaves - 0.25], [8.2, o + m.leaves + 1.35], [8.21, o + m.over - 0.35], [10.5, o + m.over + 1.94]], flat)[0]);
    const [x, y, z] = keys(t, pick([[6.6, 960, 760, 1.35], [8.0, 960, 800, 1.55], [8.9, 960, 860, 2.3], [10.5, 960, 860, 2.4]], [[6.6, 960, 610, 1.3], [8.0, 960, 660, 1.5], [8.9, 960, 780, 2.3], [10.5, 960, 780, 2.4]]));
    look(night.world, x, y, z);
    hang(aside, pick(96, 78), pick(110)); hang(posted, pick(96, 130));
    if (TALL) guard.at({ ...RIG.doing("leans", t), bar: 2, y: 78 + 420 * (1 - back(lin(t, 7.2, 7.6))) + 500 * ease(lin(t, 8.3, 8.55)), overL: t > 7.4 && t < 8.35 ? 2 : 1, overR: t > 7.4 && t < 8.35 ? 2 : 1, gladL: 1, gladR: 1, shades: out3(lin(t, 7.5, 7.85)) }, 960, 572 + 62 * 330 / 528);
    else { const aside = ease(lin(t, 6.98, 7.42)), hops = Math.abs(Math.sin(aside * Math.PI * 2)) * 34; guard.at({ ...blendAct("startled", "cool", t - 6.85, t - 7.35, lin(t, 7.4, 7.6)), lean: Math.sin(aside * Math.PI) * -9 }, mix(985, 1442, aside), DOCK + 96 - hops); }
    ripples.style.display = TALL ? "none" : ""; ripples.style.transform = `translate(${mix(985, 1442, ease(lin(t, 6.98, 7.42)))}px, ${DOCK + 2}px)`;
    tells.forEach((one, n) => one.at(t, 8.98 + n * 0.12, 10.3));
    const w = back(lin(t, 6.95, 7.35)), g = ease(lin(t, 8.35, 8.65)), grows = ease(lin(t, 7.35, 7.85));
    work.style.height = mix(pick(440, 320), pick(500, 376), grows) + "px"; work.style.opacity = Math.min(lin(t, 6.95, 7.05), 1 - g); work.style.transform = `translateY(${(1 - w) * 120 + g * 200}px) scale(${0.7 + 0.3 * w - 0.2 * g})`;
    lines.forEach(({ l, w }, n) => { l.style.width = w * out3(lin(t, 7.15 + n * 0.09, 7.4 + n * 0.09)) + "%"; });
    sign(aside, t, [6.88, 7.12], 8.3); sign(posted, t, [8.96, 9.2, 9.6], 10.1);
  }
  /* 4 */
  if (t > 10.0 && t < 15.0) {
    if (t >= 10.5) only("magic", ...(t > 14.72 ? ["rust"] : []));
    drop(magic, t, 10.02, W / 2, H * 0.8);
    const m = MARKS.magic, o = m.off;
    const shown = keys(t, [[10.0, o + m.press - 0.6], [10.9, o + m.press + 0.35], [10.95, o + m.types - 0.1], [12.0, o + m.asks], [13.3, o + m.proposes + 0.3], [13.55, o + m.applies - 0.05], [15.0, o + m.applies + 1.4]], flat)[0];
    shot(magic.shot, "magic", shown);
    const [x, y, z] = keys(t, pick([[10.0, 960, 900, 1.45], [10.9, 960, 850, 1.5], [11.6, m.x - 40, 700, 1.72], [13.3, m.x - 40, 700, 1.76], [13.8, 960, 800, 1.42], [15.0, 960, 790, 1.46]], [[10.0, 900, 700, 1.3], [10.9, 1100, 700, 1.42], [11.6, m.x, 660, 1.72], [13.3, m.x, 660, 1.76], [13.8, 1050, 650, 1.3], [15.0, 1040, 640, 1.34]]));
    look(magic.world, x, y, z);
    hang(mess, pick(96, 110), pick(110)); hang(ask, pick(96, 110), pick(110)); hang(right, pick(96, 110), pick(110));
{ const up = back(lin(t, 10.2, 10.5)), done = lin(t, 13.72, 13.86), jumps = RIG.doing("jumps", t - 13.8), p = done > 0 ? RIG.blend(RIG.doing("thinks", t - 11.1), jumps, done) : blendAct("startled", "thinks", t - 10.3, t - 11.1, lin(t, 11.1, 11.2));
      helper.at({ ...p, y: p.y + 460 * (1 - up) }, keys(t, pick([[11, 740], [11.6, 872], [13.4, 872], [13.8, 750]], [[11.05, 935], [11.6, 800], [13.35, 800], [13.7, 760]]))[0], DOCK + 104); }
    sign(mess, t, [10.16, 10.48, 10.72], 11.0); sign(ask, t, [11.2, 11.52], 13.2); sign(right, t, [13.9], 14.9);
  }
  /* 5 */
  if (t > 14.7 && t < 17.0) {
    if (t >= 15.0) only("rust", ...(t > 16.5 ? ["open"] : []));
    drop(rust, t, 14.72, W / 2, H / 2, 0.36);
    middle(hundred, pick(96, 180)); middle(light, pick(424, 420));
    say(hundred, t, [14.95, 15.84], 99); say(light, t, [15.95, 16.03, 16.11], 99);
    hundred.firstChild.textContent = Math.round(100 * out3(lin(t, 14.85, 15.75))) + "%"; hundred.firstChild.style.minWidth = pick(700, 486) + "px"; hundred.firstChild.style.textAlign = "right";
    waves.forEach((w, n) => { const u = ((t - 14.7) * 0.7 + n / 4) % 1; w.style.scale = 1 + u * 12; w.style.opacity = 1 - u; });
    { const up = back(lin(t, 14.98, 15.36)), dances = RIG.doing("dance", t - 15.0), on = back(lin(t, 15.5, 15.8));
      cheer.at({ ...dances, shades: Math.max(0, on), eyeL: 0, eyeR: 0, gladL: 1, gladR: 1, browL: 0, browR: 0 }, W / 2, pick(1066, 1290) + (1 - up) * 700); }
    hundred.style.scale = 1 + 0.03 * lin(t, 14.8, 16.9);
  }
  if (t > 16.4 && t < 18.8) {
    if (t >= 17.0) only("open", ...(t > 18.3 ? ["bye"] : []));
    drop(open, t, 16.5, W / 2, H / 2, 0.36);
    const at = pick([[90, 60, -7], [1210, 40, 6], [60, 660, 5], [1230, 650, -6]], [[-60, 60, -7], [560, 110, 6], [-40, 860, 5], [570, 900, -6]]);
    cards.forEach((c, n) => { const u = back(lin(t, 16.62 + n * 0.09, 17.1 + n * 0.09)), [x, y, r] = at[n], drift = lin(t, 16.6, 18.8) * 26; c.style.left = x + "px"; c.style.top = y - drift * (n % 2 ? 1 : 0.5) + "px"; c.style.transform = `scale(${0.4 + 0.6 * u}) rotate(${r * u}deg)`; c.style.opacity = lin(t, 16.62 + n * 0.09, 16.75 + n * 0.09); });
    likes.at(RIG.doing("thumb", t - 16.85), W / 2, H + 74 + 520 * (1 - back(lin(t, 16.8, 17.2))));
    middle(free, H / 2 - pick(86, 72)); say(free, t, [16.6, 17.04, 17.32, 17.52], 99);
    free.style.textShadow = `0 0 40px ${SAND},0 0 40px ${SAND},0 0 70px ${SAND},0 0 90px ${SAND}`;
  }
  /* 6 */
  if (t > 18.25) {
    if (t >= 18.8) only("bye");
    drop(bye, t, 18.3, W / 2, H / 2, 0.36);
    { const up = back(lin(t, 18.42, 18.8)), of = (c) => face.querySelector("." + c), wave = out3(lin(t, 18.9, 19.15)), hit = Math.exp(-Math.max(0, t - 19.7) * 7) * Math.sin(Math.max(0, t - 19.7) * 26) * 8, blink = Math.abs(t - 19.35) < 0.06 || Math.abs(t - 20.45) < 0.06 ? 0.15 : 1;
      of("up").setAttribute("transform", `translate(0 ${(1 - up) * 190 + hit + Math.sin(t * 3) * 2})`); of("eyes").setAttribute("transform", `translate(0 ${168 * (1 - blink)}) scale(1 ${blink})`);
      of("arm").setAttribute("d", `M70 ${250 + (1 - wave) * 60} Q-6 ${222 + (1 - wave) * 90} ${-14 + Math.sin(t * 12) * 15} ${118 + (1 - wave) * 170}`);
      of("fruit").setAttribute("transform", `translate(160 ${54 - 620 * (1 - lin(t, 19.25, 19.7) ** 2)})`);
      face.style.opacity = lin(t, 18.4, 18.5); name.art.style.left = -cut - (1 - out3(lin(t, 18.6, 19.0))) * (wide - cut) + "px"; }
    middle(easy, pick(570, 690)); say(easy, t, [19.12, 19.32, 19.44], 99);
    const v = back(lin(t, 19.55, 19.95)); link.style.left = "50%"; link.style.top = pick(742, 860) + "px"; link.style.opacity = lin(t, 19.55, 19.7); link.style.transform = `translate(-50%, ${(1 - v) * 30}px)`;
  }
  await Promise.all(waits);
};
