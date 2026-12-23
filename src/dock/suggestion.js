/* The app that usually comes next, at the end of the bar (foresight.rs). It
   looks like a guess, not like a pin, and changes only while nobody is
   reaching for the bar. */
import { dock as dockApi, invoke, logMessage } from "../api.js";
import { t } from "../i18n.js";
import { icon } from "../icons.js";
import { imageSrc } from "../image-src.js";
import { suggestionState } from "../live-state.js";
import { pinFallback } from "../pin-fallback.js";
import { menuActions } from "./context-menu.js";
import { ctxMenu, dockEl } from "./dom.js";
import { baseSize } from "./helpers.js";
import { addMenuHead, closeMenu, placeMenu, resetMenu } from "./menu-core.js";
import { S } from "./state.js";
import { setTileLabel } from "./tooltip.js";

const deps = {};
export function wireSuggestion(fns) { Object.assign(deps, fns); }

let shown = null; // what is on the bar
let tile = null;
export const reason = (it) => (it.after ? t("suggest.after").replace("{name}", () => it.after) : t("suggest.hour"));
/** What the tooltip says of the tile. */
export const suggested = (el) => (el === tile && shown ? { name: shown.name, detail: reason(shown) } : null);

/** Sent away by hand: it goes at once, whatever the pointer is over. */
let dismissed = false;
const away = (it) => { dismissed = true; return invoke("suggestion_dismiss", { program: it.program }).catch((error) => logMessage("warn", `suggestion: ${error}`)); };
function openMenu(event, it) {
  event.preventDefault(); event.stopPropagation();
  resetMenu();
  addMenuHead(it.name, reason(it));
  const { add, sep } = menuActions(ctxMenu, closeMenu);
  add("external", t("m.open"), () => dockApi.launch(it.path, []));
  add("pin", t("suggest.pin"), () => deps.addPaths([it.path]));
  sep();
  add("eye-off", t("suggest.never"), () => away(it));
  add("settings", t("suggest.settings"), () => dockApi.openSettingsTab("learning"));
  placeMenu(event);
}
function build(it) {
  const el = document.createElement("button");
  el.type = "button"; el.className = "tile suggested";
  el.style.setProperty("--size", `${baseSize()}px`);
  const face = document.createElement("span"); face.className = "suggested-face";
  const look = pinFallback({ kind: "app", ...it });
  face.style.setProperty("--fb-color", look.color); face.style.setProperty("--fb-ink", look.ink); face.textContent = look.letter || "";
  dockApi.appIcon(it.path).then((uri) => { if (uri) { const img = document.createElement("img"); img.src = imageSrc(uri); img.alt = ""; img.draggable = false; face.replaceChildren(img); face.classList.add("has-icon"); } }).catch(() => {});
  const mark = document.createElement("span"); mark.className = "suggested-mark"; mark.setAttribute("aria-hidden", "true"); mark.innerHTML = icon("sparkles");
  el.append(face, mark);
  setTileLabel(el, `${it.name} · ${reason(it)}`);
  el.addEventListener("click", () => { dockApi.launch(it.path, []).catch(() => {}); });
  el.addEventListener("contextmenu", (event) => openMenu(event, it));
  return el;
}

/** The tile to put after the pins, or null. render() asks for it. */
export function suggestionTile() {
  const now = S.cfg?.suggestNext === false ? null : suggestionState.value || null;
  if (JSON.stringify(now) !== JSON.stringify(shown) || !tile) { shown = now; tile = now ? build(now) : null; }
  tile?.style.setProperty("--size", `${baseSize()}px`);
  return tile;
}

/** Its menu, asked for by the bar that Rust draws. */
export function openSuggestionMenu(event) {
  if (!shown) return false;
  openMenu(event, shown);
  return true;
}

let following = false;
export function followSuggestion() {
  if (following) return;
  following = true;
  let waiting = 0;
  const apply = () => {
    clearTimeout(waiting);
    if (JSON.stringify(suggestionState.value || null) === JSON.stringify(shown)) return;
    // Under someone's hand the bar does not move.
    if (!dismissed && (S.pointerInside || S.stackOpen || S.dragging || S.press || (document.hasFocus() && dockEl.querySelector(":focus-visible")))) { waiting = setTimeout(apply, 1500); return; }
    dismissed = false;
    deps.render();
  };
  suggestionState.subscribe(apply);
}
