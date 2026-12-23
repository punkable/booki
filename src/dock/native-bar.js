/* The bar drawn by Rust (src-tauri/src/bar/). This page keeps its own in the same
   place, seen by nobody: it takes the pointer, the keyboard and the screen
   reader, and what opens goes beside it. While something is being moved the
   page draws the bar itself and Rust steps back. */
import { dock as dockApi, isTauri, logMessage } from "../api.js";
import { dockEl } from "./dom.js";
import { isVertical } from "./helpers.js";
import { S } from "./state.js";

const body = document.body;
let told = "";
let waiting = 0;
/** Cards whose work is still this page's, by widget. */
const cards = {};

/** Whether the page draws the bar now. */
export const drawsBar = () => !body.classList.contains("native-bar") || body.classList.contains("bar-yields");

function tell() {
  waiting = 0;
  if (!body.classList.contains("native-bar") || !S.cfg) return;
  const moving = S.dragging || S.draggingFile || S.editMode || !!S.edgeMove?.active
    || ["edge-moving", "edge-swap", "party"].some((name) => body.classList.contains(name)) || !!document.querySelector(".stack-drag-clone");
  body.classList.toggle("bar-yields", moving);
  const state = {
    yields: moving,
    tucked: body.classList.contains("tucked"),
    scroll: Math.round(isVertical() ? dockEl.scrollTop : dockEl.scrollLeft),
    launching: dockEl.querySelector(".tile.launching")?.dataset.id ?? null,
    told: cards,
  };
  const next = JSON.stringify(state);
  if (next === told) return;
  told = next;
  dockApi.barPage(state).catch(() => { told = ""; });
}
const soon = () => { waiting ||= requestAnimationFrame(tell); };

/** What the card of a widget says, while its work is done here. */
export function tellCard(widget, card) { cards[widget] = card; soon(); }

let watching = false;
/** Ask who draws the bar, now and when the setting changes. */
export async function followBarEngine() {
  if (!isTauri) return;
  const native = await dockApi.barEngine().catch((error) => { logMessage("warn", `bar engine: ${error}`); return false; });
  body.classList.toggle("native-bar", native === true);
  if (native === true && !watching) {
    watching = true;
    const classes = { attributes: true, attributeFilter: ["class"] };
    new MutationObserver(soon).observe(body, { ...classes, childList: true });
    new MutationObserver(soon).observe(dockEl, { ...classes, subtree: true });
    dockEl.addEventListener("scroll", soon, { passive: true });
  }
  told = "";
  tell();
}
