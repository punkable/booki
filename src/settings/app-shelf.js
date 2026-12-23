/* The apps that can go on the dock, from Rust, for as long as a page needs
   them: read again when Windows installs or removes something. */
import { useCallback, useEffect, useRef, useState } from "react";
import { dock } from "../api.js";

const EMPTY = { apps: [], keys: {} };

/** `wanted` false waits: the list is only read once something shows it. */
export function useAppShelf(wanted = true) {
  const [state, setState] = useState({ shelf: EMPTY, loading: true, failed: false, revision: 0 });
  const turn = useRef({ now: 0 }).current;
  const load = useCallback(async (refresh = false) => {
    const mine = ++turn.now;
    if (refresh) dock.invalidateIcons();
    setState((now) => ({ ...now, loading: true, revision: now.revision + Number(refresh) }));
    const shelf = await dock.appShelf(refresh).catch(() => null);
    if (mine === turn.now) setState((now) => ({ ...now, shelf: shelf || now.shelf, loading: false, failed: !shelf }));
  }, [turn]);
  useEffect(() => {
    if (!wanted) return undefined;
    let stop = null, live = true, timer = 0;
    load();
    dock.onSystemChange("catalog", () => { clearTimeout(timer); timer = setTimeout(() => load(true), 500); })
      .then((off) => { if (live) stop = off; else off(); }).catch(() => {});
    return () => { live = false; turn.now++; clearTimeout(timer); stop?.(); };
  }, [wanted, load, turn]);
  return { ...state, load };
}
