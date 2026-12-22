/* A task's time has come: Rust says so, and this shows it with its buttons. */
import { onReminder } from "../api.js";
import { t } from "../i18n.js";
import { S } from "./state.js";
import { persist } from "./config-sync.js";
import { notify } from "./notices.js";
import { markDone } from "./remind-model.js";

const SNOOZE_MIN = 10;
function eachPin(items, fn) { for (const item of items || []) { fn(item); eachPin(item.children, fn); } }
async function changeTask(widget, id, change) {
  eachPin(S.cfg.pinned, (pin) => {
    if (pin.id !== widget || !Array.isArray(pin.style?.tasks)) return;
    pin.style = { ...pin.style, tasks: pin.style.tasks.map((task) => (task.id === id ? change(task) : task)) };
  });
  await persist();
}

onReminder(({ widget, task, text, at }) => {
  void notify(text, at, { actions: [
    { label: t("remind.done"), run: () => changeTask(widget, task, (old) => markDone(old, true)) },
    { label: t("remind.snooze").replace("{n}", () => String(SNOOZE_MIN)), run: () => changeTask(widget, task, (old) => ({ ...old, remind: { ...old.remind, snooze: Date.now() + SNOOZE_MIN * 60000 } })) },
  ] }).catch(() => {});
});
