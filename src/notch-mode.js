/** Notch shapes: a tab attached to the edge, a floating pill, or the smart
 *  circular dot that reacts to fullscreen apps and focus. */
export function resolveNotchMode(cfg) {
  if (["floating", "smart"].includes(cfg?.notchMode)) return cfg.notchMode;
  if (cfg?.notchMode == null && cfg?.notchPeek === false) return "floating";
  return "attached";
}

/** What the notch does over a maximized window: "dim" (stays, smaller and
 *  fainter: the default), "full" (stays as it is) or "hide". `hideMaximized`
 *  is the on/off switch 1.1 and 1.2 had. */
export function overMaximized(live) {
  if (["dim", "full", "hide"].includes(live?.overMaximized)) return live.overMaximized;
  if (live?.hideMaximized === true) return "hide";
  return live?.hideMaximized === false ? "full" : "dim";
}
