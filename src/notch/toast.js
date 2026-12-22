/* A message on the notch, sometimes with buttons. Rust sizes the window for it
   and puts the notch back afterwards; this only paints. */
import { emitNoticeAction, onNotchToast, onNotchToastOut } from "../api.js";
import { icon } from "../icons.js";
import { body, toasting } from "./state.js";
import { scheduleHitReport } from "./surface.js";
import { paintPresence } from "./presence.js";
import { closeCard } from "./card.js";

const byId = (id) => document.getElementById(id);
const title = byId("notch-toast-title");
const detail = byId("notch-toast-sub");
const buttons = byId("notch-toast-actions");
let timer = null;

function clear() {
  clearTimeout(timer);
  body.classList.remove("toast", "toast-out", "toast-actionable");
  title.textContent = "";
  detail.textContent = "";
  detail.hidden = true;
  buttons.replaceChildren();
  buttons.hidden = true;
  paintPresence();
  scheduleHitReport();
}

function show({ title: text = "", detail: more = "", actionId, actions = [] } = {}) {
  const labels = actionId && Array.isArray(actions) ? actions.slice(0, 3) : [];
  closeCard(); // the window takes the message's size
  body.classList.remove("toast-out");
  body.classList.add("toast");
  body.classList.toggle("toast-actionable", labels.length > 0);
  title.textContent = text;
  detail.textContent = more;
  detail.hidden = !more;
  buttons.hidden = !labels.length;
  buttons.replaceChildren(...labels.map((label, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = button.title = String(label);
    button.addEventListener("click", async (event) => {
      event.stopPropagation();
      button.disabled = true;
      try { await emitNoticeAction(actionId, index); button.innerHTML = icon("check"); } catch (_) { button.disabled = false; }
    });
    return button;
  }));
  paintPresence();
  clearTimeout(timer);
  timer = setTimeout(clear, labels.length ? 9600 : 3200);
  scheduleHitReport();
}

onNotchToast(show);
onNotchToastOut(() => {
  if (!toasting()) return;
  body.classList.add("toast-out");
  clearTimeout(timer);
  timer = setTimeout(clear, 300);
});
// A later show must never flash an old message.
document.addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") clear(); });
