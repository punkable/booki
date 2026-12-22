/** Notifications accelerate visible surfaces; polling remains a recovery path. */
export function observeSystem(dock, handlers, onSupport) {
  let disposed = false;
  const stops = [];
  let foregroundTimer = null;
  const retain = (stop) => { if (disposed) stop(); else stops.push(stop); };
  const refreshSupport = () => dock.systemEventsSupport().then((support) => { if (!disposed) onSupport(support || {}); }).catch(() => {});
  for (const [kind, handler] of Object.entries(handlers)) dock.onSystemChange(kind, (event) => {
    if (disposed) return;
    if (kind === 'foreground') {
      // Titles can change many times a second (a terminal, a clock in a tab).
      if (!foregroundTimer) foregroundTimer = setTimeout(() => { foregroundTimer = null; if (!disposed) handler(); }, 400);
    } else handler(event);
  }).then(retain).catch(() => {});
  dock.onSystemChange('ready', refreshSupport).then(retain).catch(() => {});
  refreshSupport();
  return () => { disposed = true; clearTimeout(foregroundTimer); for (const stop of stops) stop(); };
}
export function recoveryInterval(support, kind, fallback) { return support[kind] ? 30000 : fallback; }
