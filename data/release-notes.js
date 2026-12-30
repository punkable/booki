/* What each version brought, in the language of the interface. */
import { addTexts, t, curLang } from "./i18n.js";
import english from "./locales/releases/en.js";

// The notes of every version weigh as much as half the interface: only the
// window that shows them carries them.
addTexts(english, {
  es: () => import("./locales/releases/es.js"),
  pt: () => import("./locales/releases/pt.js"),
  fr: () => import("./locales/releases/fr.js"),
  de: () => import("./locales/releases/de.js"),
});

/** A release date in the reader's language; text that does not parse is shown as written. */
export function formatReleaseDate(text, lang = curLang()) {
  try { return new Intl.DateTimeFormat(lang, { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" }).format(new Date(`${text}T00:00Z`)); }
  catch (_) { return text; }
}

/** From 1.0 on. Before that, docs/releases in the repository. */
export function previousReleases() { return [release310(), release301(), release300(), release271(), release270(), release260(), release250(), release240(), release231(), release230(), release223(), release222(), release220(), release212(), release211(), release210(), release200(), release150(), release140(), release130(), release120(), release110(), release102(), release101(), release100()]; }

/** `gains`: what is won with it, in three things. It is told before the version
    is downloaded, and in a line when it is there. */
export function currentRelease() {
  return { version: "3.1.1", date: "2026-12-30", headline: t("release311.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release311.${one}`), t(`release311.${one}t`)]),
    sections: [{ icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release311.g1t"), t("release311.g2t"), t("release311.g3t")] }],
  };
}
function release310() {
  return { version: "3.1.0", date: "2026-12-30", headline: t("release310.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release310.${one}`), t(`release310.${one}t`)]),
    sections: [{ icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release310.g1t"), t("release310.g2t"), t("release310.g3t")] }],
  };
}
function release301() {
  return { version: "3.0.1", date: "2026-12-29", headline: t("release301.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release301.${one}`), t(`release301.${one}t`)]),
    sections: [{ icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release301.g1t"), t("release301.g2t"), t("release301.g3t")] }],
  };
}
function release300() {
  return { version: "3.0.0", date: "2026-12-29", headline: t("release300.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release300.${one}`), t(`release300.${one}t`)]),
    sections: [{ icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release300.g1t"), t("release300.g2t"), t("release300.g3t")] }],
  };
}
function release271() {
  return { version: "2.7.1", date: "2026-12-28", headline: t("release271.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release271.${one}`), t(`release271.${one}t`)]), sections: [
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release271.lights"), t("release271.games"), t("release271.back"), t("release271.paste"), t("release271.real")] },
  ] };
}
function release270() {
  return { version: "2.7.0", date: "2026-12-28", headline: t("release270.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release270.${one}`), t(`release270.${one}t`)]), sections: [
    { icon: "zap", title: t("rules.title"), notes: [t("release270.says"), t("release270.byhand"), t("release270.back")] },
    { icon: "clipboard", title: t("w.clipboard"), notes: [t("release270.cards"), t("release270.keeps")] },
    { icon: "grid", title: t("release270.programs"), notes: [t("release270.mail"), t("release270.chats"), t("release270.mice")] },
    { icon: "shield", title: t("release270.calm"), notes: [t("release270.opens"), t("release270.rests"), t("release270.film"), t("release270.gestures"), t("release270.folders"), t("release270.corners")] },
  ] };
}
function release260() {
  return { version: "2.6.0", date: "2026-12-27", headline: t("release260.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release260.${one}`), t(`release260.${one}t`)]), sections: [
    { icon: "lightbulb", title: t("release260.you"), notes: [t("release260.ideas"), t("release260.thinks"), t("release260.write")] },
    { icon: "folder", title: t("release260.folders"), notes: [t("release260.sorts"), t("release260.names"), t("release260.left"), t("release260.whole")] },
    { icon: "sparkles", title: t("motion.title"), notes: [t("release260.moves"), t("release260.walks")] },
  ] };
}
function release250() {
  return { version: "2.5.0", date: "2026-12-27", headline: t("release250.headline"),
    gains: ["g1", "g2", "g3"].map((one) => [t(`release250.${one}`), t(`release250.${one}t`)]), sections: [
    { icon: "search", title: t("release250.words"), notes: [t("release250.does"), t("release250.day"), t("release250.agenda"), t("release250.clip"), t("release250.mind")] },
    { icon: "folder", title: t("release250.hand"), notes: [t("release250.folders"), t("release250.menu"), t("release250.push"), t("release250.says"), t("release250.codes")] },
    { icon: "grid", title: t("group.all"), notes: [t("release250.groupsLook"), t("release250.groupsOpen"), t("release250.groupsEdit")] },
    { icon: "clock", title: t("tab.widgets"), notes: [t("release250.widgets"), t("release250.gallery"), t("release250.player"), t("release250.pull")] },
    { icon: "sliders", title: t("release250.settings"), notes: [t("release250.parts"), t("release250.menus"), t("release250.choice"), t("release250.moods"), t("release250.steps"), t("release250.tells"), t("release250.lines"), t("release250.why"), t("release250.allup"), t("release250.offers"), t("release250.dew"), t("release250.viewer"), t("release250.system"), t("release250.stays")] },
  ] };
}
function release240() {
  return { version: "2.4.0", date: "2026-12-26", headline: t("release240.headline"), sections: [
    { icon: "sparkles", title: t("motion.title"), notes: [t("release240.moves"), t("release240.switch"), t("release240.waits"), t("release240.disk")] },
    { icon: "check", title: t("nav.yours"), notes: [t("release240.apps"), t("release240.files"), t("release240.rings"), t("release240.words")] },
  ] };
}
function release231() {
  return { version: "2.3.1", date: "2026-12-26", headline: t("release231.headline"), sections: [
    { icon: "sparkles", title: t("motion.title"), notes: [t("release231.once"), t("release231.swift"), t("release231.taskbar"), t("release231.back")] },
    { icon: "palette", title: t("tab.appearance"), notes: [t("release231.calm"), t("release231.touch")] },
    { icon: "lightbulb", title: t("learn.title"), notes: [t("release231.brain"), t("release231.weekly")] },
    { icon: "check", title: t("tab.widgets"), notes: [t("release231.told"), t("release231.hex"), t("release231.models")] },
  ] };
}
function release230() {
  return { version: "2.3.0", date: "2026-12-26", headline: t("release230.headline"), sections: [
    { icon: "palette", title: t("tab.appearance"), notes: [t("release230.glass"), t("release230.looks"), t("release230.moves")] },
    { icon: "sparkles", title: t("assist.title"), notes: [t("release230.profiles"), t("release230.updates"), t("release230.ideas")] },
    { icon: "lock", title: t("release223.yours"), notes: [t("release230.copy"), t("release230.notch")] },
  ] };
}
function release223() {
  return { version: "2.2.3", date: "2026-12-25", headline: t("release223.headline"), sections: [
    { icon: "lock", title: t("release223.yours"), notes: [t("release223.sealed"), t("release223.carry"), t("release223.back")] },
    { icon: "grid", title: t("release223.title"), notes: [t("release223.page"), t("release223.learns"), t("release223.notch")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release223.arrow")] },
  ] };
}
function release222() {
  return { version: "2.2.2", date: "2026-12-25", headline: t("release222.headline"), sections: [
    { icon: "sparkles", title: t("release222.title"), notes: [t("release222.flow"), t("release222.settings"), t("release222.chat"), t("release222.updates")] },
    { icon: "widgets", title: t("tab.widgets"), notes: [t("release222.opencode"), t("release222.devices")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release222.talk"), t("release222.click")] },
  ] };
}
function release220() {
  return { version: "2.2.0", date: "2026-12-25", headline: t("release220.headline"), sections: [
    { icon: "sparkles", title: t("assist.title"), notes: [t("release220.here"), t("release220.dock"), t("release220.magic"), t("release220.soul"), t("release220.care"), t("release220.tidy")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release220.hex"), t("release220.flash")] },
  ] };
}
function release212() {
  return { version: "2.1.2", date: "2026-12-24", headline: t("release212.headline"), sections: [
    { icon: "sparkles", title: t("assist.title"), notes: [t("release212.deeds"), t("release212.talk")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release212.key"), t("release212.store")] },
  ] };
}
function release211() {
  return { version: "2.1.1", date: "2026-12-24", headline: t("release211.headline"), sections: [
    { icon: "settings", title: t("release140.settingsTitle"), notes: [t("release211.board"), t("release211.plus")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release211.weather"), t("release211.large")] },
  ] };
}
function release210() {
  return { version: "2.1.0", date: "2026-12-24", headline: t("release210.headline"), sections: [
    { icon: "sparkles", title: t("release210.faceTitle"), notes: [t("release210.face"), t("release210.pond")] },
    { icon: "performance", title: t("release200.engineTitle"), notes: [t("release210.rust"), t("release210.one"), t("release210.light")] },
    { icon: "palette", title: t("tab.appearance"), notes: [t("release210.styles"), t("release210.preview")] },
    { icon: "grid", title: t("release150.dockTitle"), notes: [t("release210.tip"), t("release210.drag"), t("release210.right")] },
    { icon: "settings", title: t("release140.settingsTitle"), notes: [t("release210.note"), t("release210.text")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release210.fixes")] },
  ] };
}
function release200() {
  return { version: "2.0.0", date: "2026-12-24", headline: t("release200.headline"), sections: [
    { icon: "performance", title: t("release200.engineTitle"), notes: [t("release200.honest"), t("release200.dock"), t("release200.engine"), t("release200.open"), t("release200.rest")] },
    { icon: "palette", title: t("tab.appearance"), notes: [t("release200.look")] },
    { icon: "bell", title: t("notices.title"), notes: [t("release200.quiet")] },
    { icon: "sparkles", title: t("learn.title"), notes: [t("release200.learning")] },
    { icon: "headphones", title: t("release150.batteryTitle"), notes: [t("release200.pods")] },
    { icon: "settings", title: t("release140.settingsTitle"), notes: [t("release200.settings"), t("release200.pages"), t("release200.updates")] },
    { icon: "agent-working", title: t("assist.title"), notes: [t("release200.assistant"), t("release200.usage")] },
    { icon: "check", title: t("release100.reliabilityTitle"), notes: [t("release200.fixes"), t("release200.fixes2")] },
  ] };
}
function release150() {
  return { version: "1.5.0", date: "2026-12-23", headline: t("release150.headline"), sections: [
    { icon: "plugins", title: t("plugins.title"), notes: [t("release150.blip"), t("release150.hex"), t("release150.sensors"), t("release150.page")] },
    { icon: "grid", title: t("release150.dockTitle"), notes: [t("release150.menus"), t("release150.groups"), t("release150.notices"), t("release150.steady")] },
    { icon: "headphones", title: t("release150.batteryTitle"), notes: [t("release150.battery")] },
    { icon: "palette", title: t("tab.appearance"), notes: [t("release150.colors")] },
  ] };
}
function release140() {
  return { version: "1.4.0", date: "2026-12-23", headline: t("release140.headline"), sections: [
    { icon: "folder", title: t("overhaul.appsFolders"), notes: [t("release140.folders"), t("release140.pins"), t("release140.ideas")] },
    { icon: "notch", title: t("notch.section"), notes: [t("release140.notch"), t("release140.agents"), t("release140.room")] },
    { icon: "settings", title: t("release140.settingsTitle"), notes: [t("release140.settings"), t("release140.dock")] },
    { icon: "performance", title: t("release100.reliabilityTitle"), notes: [t("release140.engine")] },
  ] };
}
function release130() {
  return { version: "1.3.0", date: "2026-12-22", headline: t("release130.headline"), sections: [
    { icon: "search", title: t("sc.launcher"), notes: [t("release130.launcher")] },
    { icon: "sparkles", title: t("notch.section"), notes: [t("release130.notch"), t("release130.tray"), t("release130.notices")] },
    { icon: "settings", title: t("release130.everyday"), notes: [t("release130.reminders"), t("release130.groups"), t("release130.clipboard")] },
    { icon: "performance", title: t("release100.reliabilityTitle"), notes: [t("release130.engine"), t("release130.fixes")] },
  ] };
}
function release120() {
  return { version: "1.2.0", date: "2026-12-12", headline: t("release120.headline"), sections: [
    { icon: "palette", title: t("tab.appearance"), notes: [t("release120.finish")] },
    { icon: "widgets", title: t("tab.widgets"), notes: [t("release120.sessions")] },
    { icon: "notch", title: t("notch.section"), notes: [t("release120.notch")] },
  ] };
}
function release110() {
  return { version: "1.1.0", date: "2026-12-12", headline: t("release110.headline"), sections: [
    { icon: "settings", title: t("overhaul.home"), notes: [t("release110.home"), t("release110.dock")] },
    { icon: "performance", title: t("notch.section"), notes: [t("release110.notch")] },
    { icon: "undo", title: t("release100.reliabilityTitle"), notes: [t("release110.notes")] },
  ] };
}
function release102() {
  return { version: "1.0.2", date: "2026-10-25", headline: t("release102.headline"), sections: [
    { icon: "sparkles", title: t("notch.section"), notes: [t("release102.monitor"), t("release102.music"), t("release102.claude")] },
    { icon: "settings", title: t("release80.settingsTitle"), notes: [t("release102.saved"), t("release102.simpler")] },
    { icon: "shield", title: t("release100.reliabilityTitle"), notes: [t("release102.hover")] },
  ] };
}
function release101() {
  return { version: "1.0.1", date: "2026-10-25", headline: t("release101.headline"), sections: [
    { icon: "grid", title: t("release100.widgetsTitle"), notes: [t("release101.groups"), t("release101.widgets"), t("release101.media")] },
    { icon: "settings", title: t("release80.settingsTitle"), notes: [t("release101.editor"), t("release101.ai")] },
    { icon: "shield", title: t("release100.reliabilityTitle"), notes: [t("release101.volume"), t("release101.fixes")] },
  ] };
}
function release100() {
  return { version: "1.0.0", date: "2026-10-25", headline: t("release100.headline"), sections: [
    { icon: "grid", title: t("release100.widgetsTitle"), notes: [t("release100.board"), t("release100.appCards"), t("release100.connectivity")] },
    { icon: "eye", title: t("release100.behaviorTitle"), notes: [t("release100.behavior"), t("release100.notch"), t("release100.exceptions")] },
    { icon: "settings", title: t("release80.settingsTitle"), notes: [t("release100.about"), t("release100.visual")] },
    { icon: "shield", title: t("release100.reliabilityTitle"), notes: [t("release100.media"), t("release100.fixes")] },
  ] };
}
