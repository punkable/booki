/* The bar drawn by Rust (src-tauri/src/bar/). It takes the pointer and decides
   when it is out; this page is on the screen only while something of its own
   is open. Its bar stays in the same place, seen by nobody, so that what opens
   goes beside the right tile. While the bar goes to another edge or is being
   edited the page draws it, and Rust steps back. */
import { dock as dockApi, isTauri, logMessage } from "../api.js";
import { dockEl, stackEl } from "./dom.js";
import { S } from "./state.js";

const body = document.body;
const OPEN = "#ctx-menu:not(.hidden), .productivity-panel, .note-editor, .trash-pop, .coach, .group-view-list:not([hidden]), .stack-drag-clone, .unpin-zone";
const NOTICES = ".undo-toast:not(.hidden), .update-pill:not(.hidden)";
let firstPage = true;
/** Whether what is done once, when Booki starts, is this page's to do: Rust
 *  makes the page again each time something of it is opened. */
export const isFirstPage = () => firstPage;
let works = () => false;
/** `ask()` says whether the page has something to finish before it goes. */
export function staysWhile(ask) { works = ask; }
let told = "";
let waiting = 0;
/** Cards whose work is still this page's, by widget. */
const cards = {};

/** Whether Rust draws the bar. */
export const nativeBar = () => body.classList.contains("native-bar");
/** Whether the page draws the bar now. */
export const drawsBar = () => !nativeBar() || body.classList.contains("bar-yields");

function tell() {
  clearTimeout(waiting); waiting = 0;
  if (!nativeBar() || !S.cfg) return;
  const yields = S.editMode || !!S.edgeMove || ["edge-moving", "party"].some((name) => body.classList.contains(name));
  body.classList.toggle("bar-yields", yields);
  const tiles = [...dockEl.querySelectorAll(".tile[data-id]")];
  const before = tiles.findIndex((tile) => tile.classList.contains("drop-gap-before"));
  const state = {
    yields,
    open: S.stackOpen || stackEl.classList.contains("open") || !!document.querySelector(OPEN),
    notice: !!document.querySelector(NOTICES),
    works: works(),
    dropOn: tiles.find((tile) => tile.classList.contains("drop-target"))?.dataset.id ?? null,
    dropGap: before >= 0 ? before : tiles.at(-1)?.classList.contains("drop-gap-after") ? tiles.length : null,
    told: cards,
  };
  const next = JSON.stringify(state);
  if (next === told) return;
  told = next;
  dockApi.barPage(state).catch(() => { told = ""; });
}
// Not a frame: a page nobody sees has none.
export const soon = () => { waiting ||= setTimeout(tell, 8); };

/** What the card of a widget says, while its work is done here. */
export function tellCard(widget, card) { cards[widget] = card; soon(); }

let watching = false;
/** Ask who draws the bar, now and when the setting changes. */
export async function followBarEngine() {
  if (!isTauri) return;
  const { native, out, first } = await dockApi.barEngine().catch((error) => { logMessage("warn", `bar engine: ${error}`); return { native: false, out: true, first: true }; });
  body.classList.toggle("native-bar", native);
  firstPage = first;
  if (native) S.hiddenState = !out;
  if (native && !watching) {
    watching = true;
    const classes = { attributes: true, attributeFilter: ["class", "hidden"], childList: true };
    new MutationObserver(soon).observe(body, classes);
    for (const el of [dockEl, stackEl, ...document.querySelectorAll("#ctx-menu, .undo-toast, .update-pill")]) new MutationObserver(soon).observe(el, { ...classes, subtree: el === dockEl });
  }
  told = "";
  tell();
}
