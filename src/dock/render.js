/* Building the bar: one tile per pin, swapped in as a single DOM update. */
import { notesOf, activeNote, noteTitle } from "../notes-model.js";

import { dock as dockApi } from "../api.js";
import { imageSrc } from "../image-src.js";
import { setTileLabel } from "./tooltip.js";
import { widgetWidth } from "./layout-model.js";
import { decorateAppWidget, isAppWidget } from "./app-widgets.js";
import { icon } from "../icons.js";
import { isotype } from "../brand-mark.js";
import { isLibIcon, resolveLibIcon, libGlyphSVG } from "../icon-library.js";
import { curLang, t } from "../i18n.js";
import {
  WIDGET_GLYPHS,
  PREVIEW_WIDGETS,
  RING_DEFAULTS,
  WIDGET_META,
  canonicalWidget,
} from "../widgets-meta.js";
import {
  MEDIA_SVG,
  widgetCardHTML,
  setPreviewSubText,
  refreshPreviewMarquees,
  LIVE_WIDGETS,
} from "./widget-view.js";
import { groupAppearance } from "../group-style.js";
import { isDefaultGroupName } from "../group-name.js";
import { actionGlyph } from "../partners.js";
import { trashState } from "../live-state.js";
import { followDictation } from "./dictation.js";
import { suggestionTile } from "./suggestion.js";
import { pinFallback } from "../pin-fallback.js";
import { S } from "./state.js";
import { iconCache, baseSize, findPinnedById, menuPinTitle, widgetLabel, syncIcon, resolveIcon } from "./helpers.js";
import { pinsKey } from "../pins.js";
import { dockEl, dockKeys } from "./dom.js";
import { fitDock } from "./frame.js";
import { mediaState } from "../live-state.js";
import { paintUnread } from "./unread.js";
import { cacheWidgetEls } from "./cards/registry.js";
import { tickClocks } from "./cards/time.js";
import { syncPolls } from "./live-widgets.js";
import { syncFocus } from "./focus-dnd.js";

// Calls into modules that import this one. dock.js wires them before boot, so
// the imports never form a cycle.
const deps = {};
export function wireRender(fns) { Object.assign(deps, fns); }

// ──────────────────────────── Render ────────────────────────────

// Remember which ids were on the bar last render, so only genuinely NEW tiles
// animate in (not every tile on an unrelated re-render).
let lastRenderIds = new Set();

/* A tile stays the same element while its pin and look stay the same. Building
   the bar again for every change made each card start over: its ring empty, its
   number gone until the next reading. */
const madeFrom = new WeakMap();
function lookOf(item) {
  return [pinsKey([item]), baseSize(), S.cfg.spacing ?? 6, curLang(),
    ...[item, ...(item.children || []).slice(0, 4)].map((pin) => syncIcon(pin))];
}
function keptTile(old, look) {
  const before = old && madeFrom.get(old);
  // An icon that was not known then (null) has been filled in since.
  if (!before || before.length !== look.length || before.some((value, i) => value !== null && value !== look[i])) return null;
  if (old.classList.contains("tile-out")) return null;
  // It wears a letter and its icon has turned up.
  if (old.querySelector(".fallback") && before.some((value, i) => value === null && look[i])) return null;
  old.classList.remove("tile-in", "dragging", "unpin-slot", "merge-target");
  old.style.transition = "";
  return old;
}
function buildTile(item) {
  if (item.kind === "separator") return separatorTile(item);
  if (item.kind === "group") return groupTile(item);
  if (item.kind === "widget") return widgetTile(item);
  if (item.kind === "trash") return trashTile(item);
  if (item.kind === "action") return actionTile(item);
  return appTile(item);
}
/** An icon that could not be read a moment ago (the PC was busy) may be now. */
function retryIcons(item) {
  for (const pin of [item, ...(item.children || []).slice(0, 4)]) {
    if (pin.path && !syncIcon(pin)) resolveIcon(pin).then((src) => { if (src) render(); }).catch(() => {});
  }
}
/** A kept tile outlives the pin it was built from: use the one of now. */
const live = (item) => findPinnedById(item.id) || item;

export function render() {
  const snapshot = S.cfg;
  syncFocus(snapshot.pinned);
  const current = new Map([...dockEl.children].map((el) => [el.dataset.id, el]));
  const tiles = snapshot.pinned.map((item) => {
    const look = lookOf(item);
    const kept = keptTile(current.get(item.id), look);
    if (kept) {
      if (kept.querySelector(".fallback")) retryIcons(item);
      return kept;
    }
    const el = buildTile(item);
    madeFrom.set(el, look);
    // Fade+scale in only the tiles that weren't on the bar before.
    if (!lastRenderIds.has(item.id)) el.classList.add("tile-in");
    return el;
  });
  // Take out what left, then move only what is out of place: an element that
  // is put back where it was would lose its focus and restart its animations.
  const staying = new Set(tiles);
  for (const el of [...dockEl.children]) if (!staying.has(el)) el.remove();
  let next = dockEl.firstElementChild;
  for (const el of tiles) {
    if (el === next) next = next.nextElementSibling;
    else dockEl.insertBefore(el, next);
  }
  lastRenderIds = new Set(snapshot.pinned.map((p) => p.id));
  cacheWidgetEls();
  requestAnimationFrame(refreshPreviewMarquees);

  // Empty state opens the same searchable app/widget panel as the dock menu.
  if (!S.cfg.pinned.some((p) => p.kind !== "separator")) {
    const hint = document.createElement("button");
    hint.className = "tile hint";
    hint.style.setProperty("--size", `${baseSize()}px`);
    hint.title = t("dock.emptyAdd");
    // The capybara mascot waves you in — friendlier than a bare "+".
    hint.innerHTML =
      `<span class="label">${t("dock.emptyAdd")}</span>` +
      `<span class="hint-capy"><img src="${isotype}" alt="" draggable="false" />` +
      `<span class="hint-plus-badge">${icon("plus")}</span></span>`;
    hint.addEventListener("click", () => deps.openAddPanel(hint));
    hint.addEventListener("contextmenu", (e) => deps.openBackgroundMenu(e));
    dockEl.appendChild(hint);
  } else {
    const add = document.createElement("button");
    add.type = "button";
    add.className = "gallery-edge";
    add.setAttribute("aria-label", t("overhaul.addWidget"));
    add.innerHTML = icon("plus");
    add.addEventListener("pointerdown", (event) => event.stopPropagation());
    add.addEventListener("click", () => deps.openAddPanel(add, "widgets"));
    const guess = suggestionTile();
    if (guess) dockEl.appendChild(guess);
    dockEl.appendChild(add);
  }
  dockKeys.sync();

  fitDock();
  // Repaint widget values right away so a freshly built card never lingers on
  // its "…" placeholder (e.g. after adding a widget or any structural re-render).
  // syncPolls() paints at once and restarts timers only if the live widget
  // kinds changed; it self-guards while the dock is tucked away.
  if (!S.hiddenState) syncPolls();
  paintUnread();
  followDictation();
}

function actionTile(item) {
  const el = document.createElement("button"); el.className = "tile action-tile";
  el.dataset.id = item.id; el.dataset.action = item.action || "settings"; setTileLabel(el, menuPinTitle(item));
  el.style.setProperty("--size", `${baseSize()}px`);
  const fallback = () => { const glyph = document.createElement("span"); glyph.className = "action-icon"; glyph.innerHTML = icon(actionGlyph(item)); el.appendChild(glyph); };
  if (item.icon) {
    const img = document.createElement("img"); img.alt = "";
    img.addEventListener("error", () => { img.remove(); fallback(); }, { once: true });
    img.src = isLibIcon(item.icon) ? resolveLibIcon(item.icon) : item.icon; el.appendChild(img);
  } else fallback();
  el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
  const rm = document.createElement("span"); rm.className = "rm"; rm.setAttribute("aria-hidden", "true"); rm.innerHTML = icon("x"); rm.title = t("apps.remove");
  rm.addEventListener("pointerdown", (e) => e.stopPropagation());
  rm.addEventListener("click", (e) => { e.stopPropagation(); deps.removeItem(item.id); }); el.appendChild(rm);
  el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item))); return el;
}

function appTile(item) {
  const el = document.createElement("button");
  el.className = "tile";
  el.dataset.id = item.id;
  el.style.setProperty("--size", `${baseSize()}px`);
  // Accessible name is independent of the custom hover/focus hint.
  setTileLabel(el, item.name);

  const label = document.createElement("span");
  label.className = "label";
  label.textContent = item.name;
  el.appendChild(label);

  const addGlyph = () => {
    if (el.querySelector(":scope > .glyph, :scope > img")) return;
    const look = pinFallback(item);
    const glyph = document.createElement("span");
    glyph.className = "glyph fallback";
    glyph.style.setProperty("--fb-color", look.color);
    glyph.style.setProperty("--fb-deep", look.deep);
    glyph.style.setProperty("--fb-ink", look.ink);
    if (look.glyph) glyph.innerHTML = icon(look.glyph);
    else glyph.textContent = look.letter;
    el.appendChild(glyph);
  };
  const addImg = (src) => {
    const img = document.createElement("img");
    img.alt = item.name;
    // If the icon fails to decode, drop it, show the initial glyph, and forget
    // the cached value so a later render can try extracting it again.
    img.addEventListener("error", () => {
      img.remove();
      iconCache.delete(item.path);
      addGlyph();
    });
    img.src = imageSrc(src);
    el.appendChild(img);
  };
  // Show the icon we already have instantly; otherwise a shimmer skeleton while
  // it extracts (cold app icons take a beat on Windows) — never a blank tile.
  const now = syncIcon(item);
  if (now) {
    addImg(now);
  } else {
    const skel = document.createElement("span");
    skel.className = "glyph skel";
    el.appendChild(skel);
    resolveIcon(item)
      .then((src) => { skel.remove(); src ? addImg(src) : addGlyph(); })
      .catch(() => { skel.remove(); addGlyph(); });
  }

  // Remove badge — only visible in edit mode.
  const rm = document.createElement("span");
  rm.className = "rm"; rm.setAttribute("aria-hidden", "true");
  rm.innerHTML = icon("x");
  rm.title = t("apps.remove");
  rm.addEventListener("pointerdown", (e) => e.stopPropagation());
  rm.addEventListener("click", (e) => {
    e.stopPropagation();
    deps.removeItem(item.id);
  });
  el.appendChild(rm);

  if (isAppWidget(item)) decorateAppWidget(el, item, { mediaTile: (w) => widgetTile(w, { inFlyout: true }) });

  el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
  el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item)));
  return el;
}

// A "folder"/group tile — shows up to four child icons in a mini grid (iOS-style)
// and opens a flyout with its contents on click.
export function refreshGroupTile(item) {
  const el = [...dockEl.querySelectorAll(".tile.group")].find((node) => node.dataset.id === item.id);
  if (!el) return;
  const next = groupTile(item);
  setTileLabel(el, next.getAttribute("aria-label"));
  el.classList.toggle("unnamed", next.classList.contains("unnamed"));
  const label = el.querySelector(".label");
  if (label) label.textContent = next.querySelector(".label")?.textContent || "";
  el.classList.toggle("tinted", next.classList.contains("tinted"));
  el.classList.toggle("badge-group", next.classList.contains("badge-group"));
  for (const key of ["--group-color", "--group-ink"]) {
    const value = next.style.getPropertyValue(key);
    if (value) el.style.setProperty(key, value);
    else el.style.removeProperty(key);
  }
  el.querySelector(".group-grid")?.replaceWith(next.querySelector(".group-grid"));
}

function groupTile(item) {
  const el = document.createElement("button");
  el.className = "tile group";
  el.dataset.id = item.id;
  el.style.setProperty("--size", `${baseSize()}px`);
  const look = groupAppearance(item);
  if (look.color) { el.style.setProperty("--group-color", look.color); el.style.setProperty("--group-ink", look.ink); el.classList.add("tinted"); }
  if (isDefaultGroupName(item.name)) el.classList.add("unnamed");
  setTileLabel(el, menuPinTitle(item));

  const grid = document.createElement("span");
  grid.className = "group-grid";
  const setMiniImg = (mini, src) => {
    const img = document.createElement("img");
    img.src = imageSrc(src);
    img.alt = "";
    mini.appendChild(img);
  };
  const setMiniLetter = (mini, child) => {
    const look = pinFallback(child);
    mini.classList.add("fallback");
    mini.style.setProperty("--fb-color", look.color);
    mini.style.setProperty("--fb-deep", look.deep);
    mini.style.setProperty("--fb-ink", look.ink);
    if (look.glyph) mini.innerHTML = icon(look.glyph);
    else mini.textContent = look.letter;
  };
  const kids = (item.children || []).slice(0, 4);
  for (const child of kids) {
    const mini = document.createElement("span");
    mini.className = "group-mini";
    if (child.kind === "widget") {
      // A grouped widget previews as its glyph in the widget's own colour.
      mini.classList.add("mini-widget");
      mini.style.setProperty("--mini-accent", WIDGET_META[child.widget]?.accent || "var(--accent)");
      mini.innerHTML = WIDGET_GLYPHS[child.widget] ? icon(WIDGET_GLYPHS[child.widget]) : icon("sparkles");
    } else if (child.kind === "action" && !child.icon) {
      mini.innerHTML = icon(actionGlyph(child));
    } else {
      const now = syncIcon(child);
      if (now) {
        setMiniImg(mini, now);
      } else {
        mini.classList.add("skel");
        resolveIcon(child)
          .then((src) => { mini.classList.remove("skel"); src ? setMiniImg(mini, src) : setMiniLetter(mini, child); })
          .catch(() => { mini.classList.remove("skel"); setMiniLetter(mini, child); });
      }
    }
    grid.appendChild(mini);
  }
  if (!kids.length) grid.innerHTML = icon("grid");
  if (look.glyph) {
    // A glyph makes the group a solid badge in its colour.
    el.classList.add("badge-group");
    grid.innerHTML = libGlyphSVG(look.glyph);
  } else if (item.icon) {
    const fallback = [...grid.childNodes];
    const cover = document.createElement("img"); cover.className = "group-cover"; cover.alt = "";
    cover.addEventListener("error", () => grid.replaceChildren(...fallback), { once: true });
    cover.src = isLibIcon(item.icon) ? resolveLibIcon(item.icon) : item.icon;
    grid.replaceChildren(cover);
  }
  el.appendChild(grid);

  const label = document.createElement("span");
  label.className = "label";
  label.textContent = isDefaultGroupName(item.name) ? "" : item.name;
  el.appendChild(label);

  const rm = document.createElement("span");
  rm.className = "rm"; rm.setAttribute("aria-hidden", "true");
  rm.innerHTML = icon("x");
  rm.title = t("apps.remove");
  rm.addEventListener("pointerdown", (e) => e.stopPropagation());
  rm.addEventListener("click", (e) => {
    e.stopPropagation();
    deps.removeItem(item.id);
  });
  el.appendChild(rm);

  el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
  el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item)));
  return el;
}

// Recycle Bin pin: drop files on it to delete (with an in-dock confirmation);
// click opens the bin. The icon tints when the bin has items in it.
function trashTile(item) {
  const el = document.createElement("button");
  el.className = "tile trash";
  el.dataset.id = item.id;
  el.style.setProperty("--size", `${baseSize()}px`);
  setTileLabel(el, t("trash.name"));
  el.innerHTML =
    `<span class="label">${t("trash.name")}</span>` +
    `<span class="badge trash-count"></span>` +
    `<span class="trash-glyph">${icon("trash")}</span>`;
  el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
  el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item)));
  paintTrash(trashState.value, el);
  return el;
}

/** The bin's icon and count. */
export function paintTrash(count = 0, tile = dockEl.querySelector(".tile.trash")) {
  if (!tile) return;
  tile.classList.toggle("full", count > 0);
  const badge = tile.querySelector(".trash-count");
  if (badge) badge.textContent = count > 0 ? (count > 99 ? "99+" : String(count)) : "";
  setTileLabel(tile, count > 0 ? `${t("trash.name")} · ${count}` : t("trash.name"));
}

function separatorTile(item) {
  const el = document.createElement("div");
  el.className = "tile separator";
  el.dataset.id = item.id;
  el.style.setProperty("--size", `${Math.round(baseSize() * 0.5)}px`);
  el.innerHTML = `<span class="sep-line"></span>`;
  el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
  el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item)));
  return el;
}

// ───────────────────────────── Widgets ─────────────────────────────
// macOS-style "cards" living in the dock: a live clock, CPU%, RAM% and network
// throughput. Cheap by design — stats only poll while the dock is visible.

export function widgetTile(item, { inFlyout = false } = {}) {
  const type = canonicalWidget(item.widget || "clock") || "clock";
  const st = item.style || {};
  const el = document.createElement("button");
  el.className = "tile widget" + (inFlyout ? " in-flyout" : "");
  el.dataset.id = item.id;
  el.dataset.widget = type;
  el.dataset.span = String(st.span || "auto");
  el.style.setProperty("--widget-width", `${widgetWidth(type, baseSize(), S.cfg.spacing ?? 6, st)}px`);
  el.dataset.variant = st.variant || "glass";
  if (type === "media" && st.scrollVolume) el.dataset.scrollVolume = "1";
  if (st.color) el.style.setProperty("--w-accent", st.color);
  else if (RING_DEFAULTS[type]) {
    el.style.setProperty("--w-accent", RING_DEFAULTS[type]);
    el.dataset.autoAccent = "1"; // no custom color set → the battery ring may still shift to red when low
  } else if (WIDGET_META[type]) {
    el.style.setProperty("--w-accent", WIDGET_META[type].accent);
  }
  if (st.animated) el.classList.add("animated");
  if (st.icon === false) el.classList.add("no-ico");
  el.style.setProperty("--size", `${baseSize()}px`);
  setTileLabel(el, widgetLabel(type));
  if (LIVE_WIDGETS.includes(type)) el.setAttribute("aria-live", "polite");

  const card = document.createElement("span");
  card.className = "w-card";
  if (PREVIEW_WIDGETS.includes(type)) el.classList.add("preview");
  card.innerHTML = widgetCardHTML(type, st);
  el.appendChild(card);

  // On the bar the widget is a full dock tile (removable, draggable, right-click
  // menu). Inside a group flyout it's just a live read-out — the flyout supplies
  // its own take-out/remove and drag-out gestures, so skip the dock wiring.
  if (!inFlyout) {
    const rm = document.createElement("span");
    rm.className = "rm"; rm.setAttribute("aria-hidden", "true");
    rm.innerHTML = icon("x");
    rm.title = t("apps.remove");
    rm.addEventListener("pointerdown", (e) => e.stopPropagation());
    rm.addEventListener("click", (e) => {
      e.stopPropagation();
      deps.removeItem(item.id);
    });
    el.appendChild(rm);
    el.addEventListener("contextmenu", (e) => deps.openMenu(e, live(item)));
    el.addEventListener("pointerdown", (e) => deps.onPointerDown(e, el, live(item)));
  }
  if (type === "media") {
    el.classList.add("media");
    const art = document.createElement("img");
    art.className = "w-art";
    art.alt = "";
    card.prepend(art);
    el.querySelector(".w-label").textContent = t("w.media");
    el.querySelector(".w-value").textContent = "—";
    el.querySelector(".w-bar").style.display = "none";
    // Explicit quick controls remain available; clicking the card opens its panel.
    const controls = document.createElement("span");
    controls.className = "w-controls";
    const mkCtl = (label, svg, fn, cls) => {
      const b = document.createElement("button");
      b.className = "w-ctl" + (cls ? ` ${cls}` : "");
      b.title = label;
      b.setAttribute("aria-label", label);
      b.innerHTML = svg;
      b.addEventListener("pointerdown", (e) => e.stopPropagation());
      b.addEventListener("click", async (e) => {
        e.stopPropagation();
        // A failing native media call must never bubble as an uncaught error.
        try { await fn(); } catch (_) {}
        setTimeout(() => mediaState.refresh().catch(() => {}), 350); // refresh title/state right away
      });
      controls.appendChild(b);
    };
    mkCtl(t("w.prev"), MEDIA_SVG.prev, () => dockApi.mediaPrev());
    mkCtl(t("w.playPause"), MEDIA_SVG.play, () => dockApi.mediaToggle(), "w-ctl-toggle");
    mkCtl(t("w.next"), MEDIA_SVG.next, () => dockApi.mediaNext());
    card.appendChild(controls);
  }
  if (["clock", "focus", "calendar", "weather"].includes(type)) tickClocks();
  if (type === "notes") {
    el.querySelector(".w-pv-title").textContent = t("w.notes");
    const list = notesOf(st), first = noteTitle(activeNote(st).text);
    const sub = list.length > 1 ? `${first || t("w.notesEmpty")} · ${t("notes.count").replace("{n}", () => list.length)}` : first;
    setPreviewSubText(el, sub || t("w.notesEmpty"), !sub);
    setTileLabel(el, widgetLabel("notes"));
  }
  if (type === "clipboard") {
    el.querySelector(".w-pv-title").textContent = t("w.clipboard");
    setPreviewSubText(el, t("clip.empty"), true);
  }
  return el;
}
