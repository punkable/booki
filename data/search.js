/* What can be looked for in Settings: the text a setting is labelled with, the
   page that has it, the setting it hangs from and other names people use for
   it. scripts/bar-assets.mjs writes the copy Rust reads. */

export const SEARCH_INDEX = [
  ["dock.behavior", "dock"], ["beh.hide", "dock"], ["beh.show", "notch"], ["beh.hidden", "notch"], ["be.notchPresence", "notch"], ["be.hideDelay", "dock"], ["be.hideInFullscreen", "dock"],
  ["presence.preview", "notch"], ["notchPage.learn", "learning"], ["presence.hideVideo", "notch"], ["presence.maximized", "notch"], ["presence.predict", "notch"], ["presence.criticalPower", "notch"], ["beh.apps", "dock"], ["appNotice.toggle", "notch"], ["appNotice.badges", "notch"],
  ["notch.section", "notch"], ["beh.live", "notch"], ["notch.song", "notch"], ["notch.film", "notch"], ["notch.rest", "notch"], ["beh.liveTimer", "notch"], ["beh.liveBattery", "notch"], ["beh.liveVolume", "notch"], ["beh.liveDownload", "notch"], ["beh.liveCapture", "notch"], ["beh.liveTray", "notch"], ["notch.music", "notch"], ["notices.ai", "notch"],
  ["be.position", "dock"], ["be.monitor", "dock"], ["be.edgeGap", "dock"],
  ["ap.theme", "appearance"], ["themes.title", "appearance"], ["styles.title", "appearance"], ["dock.intensity", "appearance"], ["finish.title", "appearance"], ["surface.color", "appearance"],
  ["ap.iconSize", "appearance"], ["ap.spacing", "appearance"], ["ap.radius", "appearance"],
  ["dock.more", "dock"], ["motion.title", "appearance"], ["be.magnify", "appearance"], ["be.zoom", "appearance"], ["be.bounce", "appearance"], ["overhaul.overflow", "dock"],
  ["be.showLabels", "appearance"], ["be.showIndicators", "appearance"], ["be.focusRunning", "dock"], ["be.alwaysOnTop", "dock"],
  ["be.taskbarFollow", "dock"],
  ["notices.devices", "notch"], ["notices.updates", "notch"], ["activity.title", "activity"], ["assist.title", "assistant"], ["mind.page", "mind"], ["assist.model", "mind"], ["assist.global", "mind"], ["assist.quota", "mind"], ["assist.sends", "mind"], ["help.title", "mind"], ["learn.on", "learning"], ["learn.next", "learning"], ["learn.week", "learning"], ["look.tiles", "appearance"], ["learn.known", "learning"], ["learn.forget", "learning"],
  ["plugins.title", "plugins"], ["tab.widgets", "widgets"], ["overhaul.appsFolders", "apps"],
  ["ap.language", "system"], ["be.autostart", "system"], ["sc.toggle", "system"], ["sc.launcher", "system"], ["autoProf.title", "profiles"], ["sc.positions", "system"], ["faq.link.data", "system"],
  ["updates.title", "updates"], ["updates.auto", "updates"], ["updates.past", "updates"], ["tab.profiles", "profiles"], ["ap.backup", "profiles"], ["backup.auto", "profiles"], ["gen.captureVisible", "system"], ["gen.ctxMenu", "system"],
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
  "assist.model": "mind.page", "assist.global": "mind.page", "assist.quota": "mind.page", "assist.sends": "mind.page", "help.title": "mind.page",
  "look.tiles": "finish.title", "learn.next": "learn.on", "learn.week": "learn.on", "learn.known": "learn.on",
  "be.zoom": "be.magnify", "be.bounce": "be.magnify",
};


export const SEARCH_ALIASES = {
  "notch.song": "musica cancion spotify podcast reproductor sonando music song player playing",
  "notch.rest": "notch personalizado frase texto propio tiempo clima proxima tarea evento custom text weather next task event idle",
  "notch.film": "pelicula serie youtube video cancion musica controles botones barra adelantar posicion clic sin querer reproduccion movie film song seek skip controls accidental click",
  "motion.title": "animaciones animacion movimiento transiciones velocidad rapido apagar efectos animations motion speed fast instant transitions",
  "updates.title": "actualizar booki buscar actualizaciones update updates nueva version reiniciar",
  "updates.auto": "automatico automatic actualizaciones buscar",
  "updates.past": "novedades cambios historial versiones changelog what is new",
  "plugins.title": "plugins complementos instalar quitar configurar headsetcontrol audio yt-dlp descargas winget actualizaciones openrgb iluminacion librehardwaremonitor sensores temperaturas",
  "ap.theme": "tema theme claro oscuro light dark modo mode",
  "ap.accent": "color colour acento accent fondo wallpaper pantone paleta palette",
  "themes.title": "color colour colores windows barra tareas taskbar fondo pantalla wallpaper acento accent automatico automatic tema theme paleta palette cuentagotas dropper",
  "dock.intensity": "intensidad solidez opacity opacidad translucidez translucency translucent mica acrylic material cristal vidrio glass",
  "surface.color": "color cristal tint tinta fondo glass tint surface background barra tareas taskbar wallpaper",
  "finish.title": "estilo style material acabado tinta ink niebla mist acrilico acrylic finish vidrio glass cristal mica claro clear transparente transparent solido solid sin fondo none acrilico acrylic transparencia",
  "ap.translucency": "transparencia translucidez opacity material strength",
  "dock.behavior": "ocultar esconder auto hide hidden smart inteligente comportamiento behavior siempre visible",
  "be.hideInFullscreen": "pantalla completa fullscreen juego pelicula movie presentation ocultar",
  "be.taskbarFollow": "taskbar barra tareas autohide ocultar windhawk seguir follow",
  "beh.live": "avisos notificaciones descargas dispositivos actualizaciones silenciar notices notifications mute quiet",
  "activity.title": "historial registro deshacer quitada desinstalada log history undo removed",
  "mind.page": "ia ai inteligencia artificial intelligence opencode go clave key modelo model basica basic conectar connect",
  "assist.title": "ordenar organizar pedir asistente assistant ask tidy organize",
  "assist.global": "deepseek longcat flash pro global region modelos models",
  "assist.quota": "cuota limite uso opencode go quota limit usage",
  "learn.on": "aprender inteligencia ideas recomendaciones sugerencias learn smart suggestions recommendations",
  "look.tiles": "casillas apps fondo de iconos tiles boxes plate",
  "learn.week": "revision semanal repaso semana weekly review week",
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
