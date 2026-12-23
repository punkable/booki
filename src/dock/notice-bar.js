/* One line beside the bar: what happened, or a question, and what can be done
   about it. Every notice, confirmation and small editor of the dock is this
   same piece, so they read alike and none of them grows into a panel. */
import { icon } from "../icons.js";

/** Fill `host` and return its buttons.
 *  `text` is said in full weight, `detail` after it and quieter; `hint` is what
 *  only someone who stops to look needs. `field` is an input in place of both. */
export function fillNotice(host, { glyph = "", image = "", tone = "", text = "", detail = "", hint = "", field = null, actions = [] }) {
  host.dataset.tone = tone;
  const parts = [];
  if (image || glyph) {
    const face = document.createElement("span"); face.className = "notice-face"; face.setAttribute("aria-hidden", "true");
    if (image) { const img = document.createElement("img"); img.alt = ""; img.src = image; face.append(img); }
    else face.innerHTML = icon(glyph);
    parts.push(face);
  }
  if (field) parts.push(field);
  else {
    const copy = document.createElement("span"); copy.className = "notice-copy";
    const line = document.createElement("strong"); line.textContent = text; copy.append(line);
    if (detail) { const more = document.createElement("small"); more.textContent = detail; copy.append(more); }
    const whole = hint || [text, detail].filter(Boolean).join(" · ");
    copy.addEventListener("pointerenter", () => { copy.title = hint || copy.scrollWidth > copy.clientWidth || [...copy.children].some((el) => el.scrollWidth > el.clientWidth) ? whole : ""; });
    parts.push(copy);
  }
  const buttons = actions.map(({ label, glyph: mark, kind = "" }) => {
    const button = document.createElement("button"); button.type = "button";
    button.className = `notice-btn ${kind}`.trim();
    if (mark) button.innerHTML = icon(mark);
    const name = document.createElement("span"); name.textContent = label; button.append(name);
    return button;
  });
  host.replaceChildren(...parts, ...buttons);
  buttons.forEach((button, i) => button.addEventListener("click", () => actions[i].run?.(button)));
  return buttons;
}
