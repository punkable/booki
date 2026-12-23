/* What a pin is called and what it is, for lists and pages in Settings. */
import { t } from "../i18n.js";
import { groupTitle } from "../group-name.js";
import { isDictate } from "../partners.js";
import { canonicalWidget, widgetDisplayName } from "../widgets-meta.js";

export function pinLabel(item) {
  if (item.kind === "action" && (!item.name || item.name === "Booki")) return t(isDictate(item) ? "hex.dictate" : "m.settings");
  if (item.kind === "widget") return item.style?.device || widgetDisplayName(canonicalWidget(item.widget) || item.widget, t);
  if (item.kind === "group") return groupTitle(item, pinLabel);
  if (item.name) return item.name;
  if (item.kind === "trash") return t("trash.name");
  return item.kind === "separator" ? t("m.separator") : item.path?.split(/[\\/]/).pop() || t("workspace.addApp");
}

export function kindLabel(item) {
  if (item.kind === "group") return t("library.kind.group").replace("{n}", () => String(item.children?.length || 0));
  if (item.kind === "folder") return t("library.kind.folder");
  if (item.kind === "widget") return t("library.kind.widget");
  if (item.kind === "app") return t(/^https?:/i.test(item.path || "") ? "library.kind.web" : "library.kind.app");
  return t("library.kind.other");
}
