/* Short, non-blocking notices: on the notch while the dock is tucked away,
   beside the bar while it is out. Never hides the dock, never steals focus.
   While a focus block runs or Windows' Do not disturb is on, notices wait and
   are shown when it ends; only critical ones (a nearly flat battery) pass. */
import { invoke, onNoticeAction } from "../api.js";
import { note } from "../activity.js";
import { t } from "../i18n.js";
import { S } from "./state.js";
import { createNoticeActions } from "./notice-actions.js";
import { showNoticeToast } from "./undo-toast.js";
import { isFocusing, dndActive, onFocusDndChange, checkDnd } from "./focus-dnd.js";

const HELD_MAX = 5;
const held = [];
let heldTimer = null;
const noticeActions = createNoticeActions();
onNoticeAction((payload) => noticeActions.dispatch(payload).catch(() => showNoticeToast(t("overhaul.failed"))));

async function show(title, detail, actions = [], glyph) {
  let onNotch = false;
  const registered = actions.length ? noticeActions.register(actions) : null;
  try { onNotch = await invoke("notch_notice", { title, detail, actionId: registered?.id || null, actionLabels: registered?.labels || [] }); } catch (_) { onNotch = false; }
  if (!onNotch) { if (registered) noticeActions.revoke(registered.id); showNoticeToast(title, detail, actions, glyph); }
}

export const quiet = () => isFocusing() || dndActive();

/** A video or a game is in front: what is not urgent waits. */
export async function pictureBusy() {
  try { return ["video", "game"].includes(String(await invoke("foreground_place") || "")); }
  catch (_) { return false; }
}

/** `kind` lets someone turn off that sort of notice: "downloads", "devices",
 *  "updates" or "ai". Updates are only noted down unless asked for. */
export const allows = (kind) => !kind || (S.cfg?.notices?.[kind] ?? kind !== "updates") !== false;

export async function notify(title, detail = "", { critical = false, actions = [], glyph, kind = "" } = {}) {
  if (!allows(kind)) return;
  if (!critical) await checkDnd();
  if (!critical && quiet()) {
    if (!held.some((entry) => entry.title === title && entry.detail === detail)) held.push({ title, detail, actions, glyph });
    // More than a few at once would be a pile to go through: those are written down.
    if (held.length > HELD_MAX) { const old = held.shift(); void note("held", [old.title], { detail: old.detail }); }
    watchHeld();
    return;
  }
  await show(title, detail, actions, glyph);
}

function flushHeld() {
  if (quiet() || !held.length) return;
  clearTimeout(heldTimer); heldTimer = null;
  held.splice(0).forEach(({ title, detail, actions, glyph }, i) => setTimeout(() => { void notify(title, detail, { actions, glyph }).catch(() => {}); }, i * 4000));
}
// A held notice must resume even with no Focus widget or a hidden dock.
// Keep a timer only while there is work to deliver.
function watchHeld() {
  if (heldTimer || !held.length) return;
  heldTimer = setTimeout(async () => {
    heldTimer = null;
    await checkDnd();
    flushHeld();
    watchHeld();
  }, 10000);
}
onFocusDndChange(flushHeld);
