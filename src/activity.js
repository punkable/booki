/* What Booki did by itself (activity.rs): kept to be read later, never said
   over what someone is doing. */
import { invoke, logMessage } from "./api.js";
import { t } from "./i18n.js";

/** @param {string} kind @param {string[]} names @param {{ detail?: string, pins?: object[] }} more */
export function note(kind, names = [], { detail = "", pins = [] } = {}) {
  return invoke("activity_add", { entry: { kind, names, detail, pins } }).catch((error) => logMessage("warn", `activity: ${error}`));
}

const listed = (names) => names.join(", ");
/** An entry as a line and what explains it. */
export function sentence({ kind, names, detail }) {
  if (kind === "gone") return { glyph: "trash", title: t("activity.gone").replace("{names}", () => listed(names)), detail: t(names.length > 1 ? "activity.goneMany" : "activity.goneOne") };
  if (kind === "updates") return { glyph: "refresh", title: t("up.found").replace("{n}", () => detail), detail: "" };
  return { glyph: "bell", title: names[0] || t("activity.held"), detail };
}
