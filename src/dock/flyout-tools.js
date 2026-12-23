/* The tools folders and groups share, out of the way until wanted: a search
   that unfolds when someone types, and one button with how things are shown. */
import { icon } from "../icons.js";
import { scheduleHitReport } from "./hit-regions.js";
import { applyFrame } from "./frame.js";
import { S } from "./state.js";

export function headButton(glyph, label, onClick) {
  const button = document.createElement("button");
  button.type = "button"; button.className = "stack-close stack-tool";
  button.innerHTML = icon(glyph); button.title = label; button.setAttribute("aria-label", label);
  button.addEventListener("click", (event) => { event.stopPropagation(); onClick(event); });
  return button;
}

/** `row` goes under the header, `button` in it. Typing anywhere in the flyout
 *  opens it, so nobody has to find it first. */
export function flyoutSearch(stack, { label, value = "", open = false, onInput }) {
  const row = document.createElement("div"); row.className = "group-toolbar"; row.hidden = !open && !value;
  const field = document.createElement("label"); field.className = "group-search-field";
  const glyph = document.createElement("span"); glyph.innerHTML = icon("search"); glyph.setAttribute("aria-hidden", "true");
  const input = document.createElement("input"); input.type = "search"; input.maxLength = 256;
  input.placeholder = label; input.setAttribute("aria-label", label); input.value = value;
  field.append(glyph, input); row.append(field);
  const show = (visible) => {
    row.hidden = !visible; button.setAttribute("aria-expanded", String(visible)); applyFrame();
    // One row more or less: the flyout keeps its place over the bar.
    if (S.pendingReplace) requestAnimationFrame(S.pendingReplace);
    if (visible) input.focus(); else if (input.value) { input.value = ""; onInput(""); }
  };
  const button = headButton("search", label, () => show(row.hidden));
  button.setAttribute("aria-expanded", String(!row.hidden));
  input.addEventListener("input", () => onInput(input.value));
  const keydown = (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") { event.preventDefault(); event.stopPropagation(); show(true); input.select(); return; }
    if (event.key === "Escape" && !row.hidden && (input.value || event.target === input)) { event.preventDefault(); event.stopPropagation(); show(false); stack.querySelector(".stack-grid button")?.focus({ preventScroll: true }); return; }
    if (event.key.length !== 1 || event.key === " " || event.ctrlKey || event.metaKey || event.altKey || event.target.matches("input, textarea, select, [contenteditable]")) return;
    // The letter that opened it belongs to the search.
    show(true);
  };
  stack.addEventListener("keydown", keydown);
  // A click leaves the focus on the tile that opened it: letters still search.
  const outside = (event) => { if (!stack.contains(event.target) && event.key.length === 1 && !event.target.closest?.("#ctx-menu, .group-view-list, [role=dialog]")) keydown(event); };
  document.addEventListener("keydown", outside, true);
  return { row, button, input, dispose: () => { stack.removeEventListener("keydown", keydown); document.removeEventListener("keydown", outside, true); } };
}

/** One button and a Fluent list drawn inside the flyout. Windows draws a native
 *  list outside the dock window, and picking from it closed what was open.
 *  `sections`: `[{ title?, value, options: [{ value, text }] }]`. */
export function flyoutPicker({ glyph, label, hint = "", sections, onPick }) {
  const field = document.createElement("div"); field.className = "group-view-field";
  const button = headButton(glyph, label, () => (list.hidden ? openList() : closeList(true)));
  button.classList.add("group-view-button"); button.title = hint ? `${label} · ${hint}` : label;
  button.setAttribute("aria-haspopup", "listbox"); button.setAttribute("aria-expanded", "false");
  const list = document.createElement("div"); list.className = "group-view-list"; list.hidden = true;
  list.setAttribute("role", "listbox"); list.setAttribute("aria-label", label);
  const values = sections.map((section) => section.value);
  const options = [];
  sections.forEach((section, at) => {
    const group = document.createElement("div"); group.setAttribute("role", "group");
    if (section.title) {
      const title = document.createElement("div"); title.className = "group-view-title"; title.textContent = section.title;
      group.setAttribute("aria-label", section.title); group.append(title);
    }
    for (const { value, text } of section.options) {
      const option = document.createElement("div"); option.className = "group-view-option"; option.setAttribute("role", "option"); option.tabIndex = -1;
      option.dataset.value = value; option.dataset.section = at; option.textContent = text;
      option.addEventListener("click", (event) => { event.stopPropagation(); pick(option); });
      group.append(option); options.push(option);
    }
    list.append(group);
  });
  const paint = () => { for (const option of options) option.setAttribute("aria-selected", String(values[option.dataset.section] === option.dataset.value)); };
  const set = (value, at = 0) => { values[at] = value; paint(); };
  function pick(option) { const at = Number(option.dataset.section); set(option.dataset.value, at); closeList(true); onPick(option.dataset.value, at); }
  const away = (event) => { if (!field.contains(event.target) && !list.contains(event.target)) closeList(false); };
  function openList() {
    // On the page while open, so a short flyout cannot clip it.
    const r = button.getBoundingClientRect();
    document.body.append(list);
    const look = getComputedStyle(field);
    for (const name of ["--ink", "--ink-2", "--layer-strong", "--stroke-flyout", "--hover", "--focus-ring", "--accent", "--bg"]) {
      const value = look.getPropertyValue(name); if (value) list.style.setProperty(name, value);
    }
    list.style.color = look.color;
    list.hidden = false;
    list.style.left = `${Math.max(8, Math.min(r.right - list.offsetWidth, innerWidth - list.offsetWidth - 8))}px`;
    const below = r.bottom + 4, height = list.offsetHeight;
    list.style.top = `${below + height <= innerHeight - 8 ? below : Math.max(8, r.top - 4 - height)}px`;
    button.setAttribute("aria-expanded", "true"); scheduleHitReport();
    (options.find((o) => o.getAttribute("aria-selected") === "true") || options[0]).focus();
    document.addEventListener("pointerdown", away, true);
  }
  function closeList(refocus) {
    if (list.hidden) return;
    list.hidden = true; button.setAttribute("aria-expanded", "false");
    field.append(list); scheduleHitReport();
    document.removeEventListener("pointerdown", away, true);
    if (refocus) button.focus();
  }
  button.addEventListener("keydown", (event) => { if (["ArrowDown", "ArrowUp", "Enter", " "].includes(event.key)) { event.preventDefault(); event.stopPropagation(); openList(); } });
  list.addEventListener("keydown", (event) => {
    const at = options.indexOf(document.activeElement);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) { event.preventDefault(); options[(at + step + options.length) % options.length].focus(); }
    else if (event.key === "Home" || event.key === "End") { event.preventDefault(); options[event.key === "Home" ? 0 : options.length - 1].focus(); }
    else if (event.key === "Enter" || event.key === " ") { event.preventDefault(); if (at >= 0) pick(options[at]); }
    else if (event.key === "Escape" || event.key === "Tab") { event.preventDefault(); closeList(true); }
    else return;
    event.stopPropagation(); // Escape closes the list, not the flyout
  });
  paint(); field.append(button, list);
  return { field, button, set, close: () => closeList(false) };
}

/** Arrow keys move between the cells as they are laid out. */
export function gridArrows(grid, oneColumn) {
  grid.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.altKey || event.metaKey || event.target.matches("input, textarea, select") || event.target.closest(".w-controls")) return;
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    const cells = [...grid.querySelectorAll(".stack-item")].filter((cell) => cell.offsetParent !== null);
    const current = event.target.closest(".stack-item");
    let index = cells.indexOf(current);
    if (!cells.length) return;
    event.preventDefault();
    if (index < 0 || event.key === "Home") index = 0;
    else if (event.key === "End") index = cells.length - 1;
    else if (["ArrowLeft", "ArrowRight"].includes(event.key) || oneColumn()) index += ["ArrowLeft", "ArrowUp"].includes(event.key) ? -1 : 1;
    else {
      const origin = current.getBoundingClientRect();
      const direction = event.key === "ArrowDown" ? 1 : -1;
      let score = Infinity;
      cells.forEach((cell, candidate) => {
        const rect = cell.getBoundingClientRect();
        const delta = (rect.top - origin.top) * direction;
        const distance = delta * 4 + Math.abs(rect.left - origin.left);
        if (delta > 1 && distance < score) { index = candidate; score = distance; }
      });
    }
    const target = cells[Math.max(0, Math.min(cells.length - 1, index))];
    (target.matches("button") ? target : target.querySelector("button"))?.focus({ preventScroll: true });
    target.scrollIntoView({ block: "nearest" });
  });
}

/** Ctrl+wheel steps through the densities, like Explorer. */
export function densityWheel(grid, step) {
  let wheel = 0;
  grid.addEventListener("wheel", (event) => {
    if (!event.ctrlKey) return;
    event.preventDefault(); event.stopPropagation();
    wheel += event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? grid.clientHeight : 1);
    if (Math.abs(wheel) < 60) return;
    step(wheel < 0 ? 1 : -1); wheel = 0;
  }, { passive: false });
}
