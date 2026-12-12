// A provider event is not a session ID. With multiple windows show the
// provider's alert above a numbered picker instead of guessing a target.
export function sessionRows(windows, events, filter, attention = []) {
  const groups = new Map();
  const get = id => {
    if (!groups.has(id)) groups.set(id, { handles: new Set(), state: "idle" });
    return groups.get(id);
  };
  for (const [id, hwnd] of Array.isArray(windows) ? windows : []) {
    if (id && Number.isSafeInteger(hwnd) && hwnd) get(id).handles.add(hwnd);
  }
  for (const event of Array.isArray(events) ? events : []) {
    if (event?.provider && event.state !== "idle") get(event.provider).state = event.state;
  }
  const rank = state => ({ attention: 0, waiting: 0, error: 1, working: 2, done: 3 }[state] ?? 4);
  return [...groups].filter(([id]) => !filter || filter === id || (filter === "claude" && id === "claude-app"))
    .sort(([,a],[,b]) => rank(a.state) - rank(b.state))
    .flatMap(([provider, { handles, state }]) => {
      const rows = [];
      if (!handles.size || (handles.size > 1 && state !== "idle")) rows.push({ provider, state, hwnd: null });
      let number = 0;
      for (const hwnd of handles) {
        const direct = Array.isArray(attention) && attention.includes(hwnd);
        const status = handles.size > 1 ? "idle" : state;
        rows.push({ provider, hwnd, state: direct && rank(status) > 1 ? "attention" : status, number: handles.size > 1 ? ++number : null });
      }
      return rows;
    }).sort((a, b) => rank(a.state) - rank(b.state));
}
