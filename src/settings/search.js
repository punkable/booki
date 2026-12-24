/* Settings search: the option index and the matcher.

   Pure apart from t(), so it can be unit-tested in Node without React or a
   browser — see tests/settings-search.test.mjs. Extracted from settings.jsx,
   which had grown to 3600 lines with this buried in the middle. */
import { t } from "../i18n.js";

// Searchable option index: the i18n key a setting is labelled with → the page
// that hosts it. The label must match the row's data-setting-label so the
// result can scroll to it.
export const SEARCH_INDEX = [
  ["dock.behavior", "dock"], ["beh.hide", "dock"], ["beh.show", "notch"], ["beh.hidden", "notch"], ["be.notchPresence", "notch"], ["be.hideDelay", "dock"], ["be.hideInFullscreen", "dock"],
  ["presence.preview", "notch"], ["notchPage.learn", "learning"], ["presence.hideVideo", "notch"], ["presence.maximized", "notch"], ["presence.predict", "notch"], ["presence.criticalPower", "notices"], ["beh.apps", "dock"], ["appNotice.toggle", "notices"], ["appNotice.badges", "notices"],
  ["notch.section", "notch"], ["beh.live", "notch"], ["beh.liveMedia", "notch"], ["beh.liveTimer", "notch"], ["beh.liveBattery", "notch"], ["beh.liveVolume", "notch"], ["beh.liveDownload", "notch"], ["beh.liveCapture", "notch"], ["beh.liveTray", "notch"], ["notch.music", "notch"], ["be.notchAgents", "notch"],
  ["be.position", "dock"], ["be.monitor", "dock"], ["be.edgeGap", "dock"],
  ["ap.theme", "appearance"], ["themes.title", "appearance"], ["dock.intensity", "appearance"], ["finish.title", "appearance"], ["surface.color", "appearance"],
  ["look.more", "appearance"], ["ap.iconSize", "appearance"], ["ap.spacing", "appearance"], ["ap.radius", "appearance"],
  ["dock.more", "dock"], ["be.magnify", "appearance"], ["be.zoom", "appearance"], ["be.anim", "appearance"], ["overhaul.overflow", "dock"],
  ["be.showLabels", "appearance"], ["be.showIndicators", "appearance"], ["be.focusRunning", "dock"], ["be.alwaysOnTop", "dock"],
  ["be.taskbarFollow", "dock"],
  ["notices.own", "notices"], ["activity.title", "notices"], ["assist.title", "assistant"], ["assist.model", "assistant"], ["assist.global", "assistant"], ["assist.quota", "assistant"], ["learn.on", "learning"], ["learn.next", "learning"], ["learn.known", "learning"], ["learn.forget", "learning"],
  ["guide.title", "learning"], ["plugins.title", "plugins"], ["tab.widgets", "widgets"], ["overhaul.appsFolders", "apps"],
  ["ap.language", "system"], ["be.autostart", "system"], ["sc.toggle", "system"], ["sc.launcher", "system"], ["autoProf.title", "profiles"], ["sc.positions", "system"], ["faq.link.data", "system"],
  ["ab.updates", "system"], ["tab.profiles", "profiles"], ["ap.backup", "profiles"], ["backup.auto", "profiles"], ["gen.captureVisible", "system"], ["gen.ctxMenu", "system"], ["gen.rustDock", "system"],
  ["overhaul.diagnostics", "system"], ["faq.title", "about"], ["ab.title", "about"], ["act.reset", "system"],
];

// Rows that only show under another setting (auto-hide on, glass finish,
// magnification, a picked colour…). When the row is hidden, the result goes
// to the section or switch that controls it instead of doing nothing.
export const SEARCH_PARENT = {
  "presence.preview": "beh.show",
  "presence.hideVideo": "be.notchPresence", "presence.maximized": "be.notchPresence", "presence.predict": "be.notchPresence",
  "notch.music": "beh.live", "be.hideDelay": "dock.behavior",
  "be.monitor": "be.position", "ap.accent": "themes.title",
  "dock.intensity": "finish.title", "surface.color": "finish.title",
  // Shown once a plan is connected.
  "assist.model": "assist.title", "assist.global": "assist.title", "assist.quota": "assist.title",
  "learn.next": "learn.on", "learn.known": "learn.on",
  "be.zoom": "be.magnify", "be.anim": "be.magnify",
};

const PAGE_LABELS = { plugins: "plugins.title", home: "overhaul.home", dock: "tab.dock", appearance: "tab.appearance", notch: "notch.section", widgets: "tab.widgets", apps: "overhaul.appsFolders", system: "overhaul.system", about: "ab.title", notices: "notices.title", learning: "learn.title", assistant: "assist.title" };

const SEARCH_ALIASES = {
  "ab.updates": "actualizar booki buscar actualizaciones update updates",
  "plugins.title": "plugins complementos instalar quitar configurar headsetcontrol audio yt-dlp descargas winget actualizaciones openrgb iluminacion librehardwaremonitor sensores temperaturas",
  "ap.theme": "tema theme claro oscuro light dark modo mode",
  "ap.accent": "color colour acento accent fondo wallpaper pantone paleta palette",
  "themes.title": "color colour colores windows barra tareas taskbar fondo pantalla wallpaper acento accent automatico automatic tema theme paleta palette cuentagotas dropper",
  "look.more": "acabado finish surface fondo background mica acrylic acrilico tintado tinted material cristal vidrio glass espaciado spacing redondez corners",
  "dock.intensity": "intensidad solidez opacity opacidad translucidez translucency translucent mica acrylic material cristal vidrio glass",
  "surface.color": "color cristal tint tinta fondo glass tint surface background barra tareas taskbar wallpaper",
  "finish.title": "estilo style acabado finish barra tareas taskbar vidrio glass claro clear solido solid acrilico acrylic transparencia",
  "ap.translucency": "transparencia translucidez opacity material strength",
  "dock.behavior": "ocultar esconder auto hide hidden smart inteligente comportamiento behavior siempre visible",
  "be.hideInFullscreen": "pantalla completa fullscreen juego pelicula movie presentation ocultar",
  "be.taskbarFollow": "taskbar barra tareas autohide ocultar windhawk seguir follow",
  "notices.own": "avisos notificaciones descargas dispositivos actualizaciones silenciar notices notifications mute quiet",
  "activity.title": "historial registro deshacer quitada desinstalada log history undo removed",
  "assist.title": "ia ai opencode go ordenar organizar pedir asistente assistant ask tidy organize",
  "assist.global": "deepseek longcat flash pro global region modelos models",
  "assist.quota": "cuota limite uso opencode go quota limit usage",
  "learn.on": "aprender inteligencia ideas recomendaciones sugerencias learn smart suggestions recommendations",
  "learn.next": "sugerir siguiente app prediccion suggest next predict",
  "learn.forget": "borrar historial olvidar privacidad clear history forget privacy",
  "beh.liveCapture": "microfono camara microphone camera mic privacidad privacy notch",
  "beh.liveDownload": "descargas downloads progreso progress notch",
  "beh.liveTray": "bandeja archivos tray files soltar drop notch",
  "beh.apps": "excepciones exceptions apps programas juegos games ocultar hide",
  "beh.hidden": "notch forma shape pildora pill pestana tab punto dot circulo circle pegado flotante attached floating isla island smart inteligente",
  "be.notchPresence": "notch punto isla ocultar esconder maximizada navegador trabajar molesta auto hide dot",
  "presence.maximized": "maximizada navegador edge chrome atenuar tenue dim ocultar notch",
  "appNotice.toggle": "notificaciones notifications avisos mensajes messages whatsapp slack correo mail windows notch",
  "appNotice.badges": "contador numero globo badge count unread sin leer pendientes notificaciones",
  "be.position": "posicion position borde edge arriba abajo izquierda derecha",
  "be.magnify": "zoom ampliar enlargement magnify",
  "beh.show": "revelar reveal sacar volver mostrar hover cursor click clic notch",
  "overhaul.appsFolders": "aplicaciones programas pinned apps ancladas anclar grupos grupo groups group carpeta folder web sitio papelera trash",
  "tab.widgets": "widget añadir agregar anclar galeria notas notes ia ai agentes agents claude codex chatgpt opencode hermes dispositivos devices audifonos bluetooth reloj clock cpu ram disco red sistema bateria media musica volumen nota portapapeles clipboard enfoque focus temporizador timer tareas tasks calendario clima weather",
  "sc.toggle": "atajo shortcut hotkey teclado keyboard",
  "tab.profiles": "perfil profile configuracion setup respaldo backup exportar importar export import",
};

function normalizeSearchText(value) {
  return String(value || "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLocaleLowerCase()
    .trim();
}

function fuzzySearchScore(text, term) {
  let cursor = 0;
  let gaps = 0;
  for (const char of term) {
    const next = text.indexOf(char, cursor);
    if (next < 0) return 0;
    gaps += next - cursor;
    cursor = next + 1;
  }
  return Math.max(1, 22 - gaps);
}

export function findSettings(query) {
  const normalizedQuery = normalizeSearchText(query);
  if (!normalizedQuery) return [];
  const terms = normalizedQuery.split(/\s+/).filter(Boolean);
  return SEARCH_INDEX
    .map(([key, tab]) => {
      const label = t(key);
      const tabLabel = t(PAGE_LABELS[tab]);
      const normalizedLabel = normalizeSearchText(label);
      const searchable = `${normalizedLabel} ${normalizeSearchText(tabLabel)} ${normalizeSearchText(SEARCH_ALIASES[key])}`;
      let score = normalizedLabel === normalizedQuery ? 200 : normalizedLabel.startsWith(normalizedQuery) ? 140 : 0;
      for (const term of terms) {
        const position = searchable.indexOf(term);
        // Typos are forgiven against the setting name only; across the page and
        // aliases, letters-in-order matched almost anything.
        const termScore = position >= 0 ? 70 - Math.min(position, 45) : term.length > 2 ? fuzzySearchScore(normalizedLabel, term) : 0;
        if (!termScore) return null;
        score += termScore;
      }
      return { key, tab, label, tabLabel, score };
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score || a.label.localeCompare(b.label))
    .slice(0, 8);
}
