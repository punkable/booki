/* How an open group is searched and shown. */
import { widgetDisplayName } from "../widgets-meta.js";
import { t } from "../i18n.js";
import { baseTitle } from "./app-candidates.js";
import { S } from "./state.js";
import { persist } from "./config-sync.js";
import { densityWheel, flyoutPicker, flyoutSearch, gridArrows } from "./flyout-tools.js";

const sessions = new Map();
export const GROUP_VIEWS = ["list", "small", "medium", "large"];
/** From here on, looking for something takes longer than typing it. */
const SEARCH_FROM = 17;
const norm = (value) => String(value || "").normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase();
export function filterGroup(children, query) { const q = norm(query).trim(); return children.filter((item) => norm([item.name, item.widget ? widgetDisplayName(item.widget, t) : "", baseTitle(item.path)].filter(Boolean).join(" ")).includes(q)); }

/* Filtering hides existing cells, retaining widget listeners and sensor polls. */
export function enhanceGroupView(stack, tools, grid, item) {
  const previous = sessions.get(item.id);
  const children = item.children || [];
  const empty = document.createElement("p"); empty.className = "stack-empty group-no-matches"; empty.textContent = t("refine.noMatches"); empty.hidden = true;
  grid.append(empty);
  const applySearch = () => {
    const ids = new Set(filterGroup(children, search.input.value).map((child) => child.id));
    for (const cell of grid.children) {
      if (cell === empty || cell.classList.contains("stack-empty")) continue;
      const id = cell.dataset.childId || cell.querySelector("[data-child-id]")?.dataset.childId;
      cell.hidden = !ids.has(id);
    }
    empty.hidden = !search.input.value || ids.size > 0;
    const originalEmpty = grid.querySelector(".stack-empty:not(.group-no-matches)");
    if (originalEmpty) originalEmpty.hidden = !!search.input.value;
  };
  const search = flyoutSearch(stack, { label: t("refine.searchGroup"), value: previous?.query || "", open: children.length >= SEARCH_FROM, onInput: applySearch });
  // Enter opens what the search left first.
  search.input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || !search.input.value) return;
    event.preventDefault();
    [...grid.children].find((cell) => !cell.hidden && cell.matches(".stack-cell, .stack-item"))?.querySelector("button")?.click();
  });

  let view = GROUP_VIEWS.includes(item.style?.groupView) ? item.style.groupView : "medium";
  let savedView = view;
  let timer;
  const picker = flyoutPicker({ glyph: "grid", label: t("refine.groupView"), hint: t("refine.viewHint"),
    sections: [{ value: view, options: GROUP_VIEWS.map((value) => ({ value, text: t(`refine.${value}`) })) }], onPick: (next) => changed(next) });
  const setView = (next) => { view = next; grid.dataset.view = next; picker.set(next); };
  const save = async () => {
    if (view === savedView) return;
    const live = S.cfg.pinned.find((pin) => pin.id === item.id);
    if (!live) return;
    const next = view;
    live.style = { ...live.style, groupView: next };
    if (await persist()) savedView = next;
    else if (view === next) setView(savedView);
  };
  function changed(next) { setView(next); clearTimeout(timer); timer = setTimeout(save, 350); }
  setView(view);
  applySearch();
  if (previous) requestAnimationFrame(() => { if (grid.isConnected) grid.scrollTop = previous.scroll || 0; });
  gridArrows(grid, () => view === "list");
  densityWheel(grid, (by) => changed(GROUP_VIEWS[Math.max(0, Math.min(GROUP_VIEWS.length - 1, GROUP_VIEWS.indexOf(view) + by))]));
  tools.prepend(search.button, picker.field); stack.insertBefore(search.row, grid);
  return () => {
    sessions.delete(item.id); sessions.set(item.id, { query: search.input.value, scroll: grid.scrollTop });
    while (sessions.size > 50) sessions.delete(sessions.keys().next().value);
    clearTimeout(timer); picker.close(); search.dispose(); void save();
  };
}
