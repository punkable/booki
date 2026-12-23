/* What a group is called. One nobody named says what it holds, so two of them
   are not both "Group". */
import { t } from "./i18n.js";

export function isDefaultGroupName(name) {
  return ["", "grupo", "group", "groupe", "gruppe"].includes(String(name || "").trim().toLowerCase());
}

/** @param {{ name?: string, children?: object[] }} group @param {(pin: object) => string} nameOf */
export function groupTitle(group, nameOf = (pin) => pin.name || "") {
  if (!isDefaultGroupName(group.name)) return group.name;
  const names = (group.children || []).map(nameOf).filter(Boolean);
  if (!names.length) return t("group.new");
  return names.slice(0, 2).join(", ") + (names.length > 2 ? ` +${names.length - 2}` : "");
}
