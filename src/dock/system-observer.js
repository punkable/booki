/** Notifications accelerate visible surfaces; polling remains a recovery path. */
export function observeSystem(dock, handlers, onSupport) {
  let disposed = false;
  const stops = [];
  const retain = (stop) => { if (disposed) stop(); else stops.push(stop); };
  const refreshSupport = () => dock.systemEventsSupport().then((support) => { if (!disposed) onSupport(support || {}); }).catch(() => {});
  for (const [kind, handler] of Object.entries(handlers)) dock.onSystemChange(kind, (event) => { if (!disposed) handler(event); }).then(retain).catch(() => {});
  dock.onSystemChange('ready', refreshSupport).then(retain).catch(() => {});
  refreshSupport();
  return () => { disposed = true; for (const stop of stops) stop(); };
}
export function recoveryInterval(support, kind, fallback) { return support[kind] ? 30000 : fallback; }
