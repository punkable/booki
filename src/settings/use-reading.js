import { useEffect, useState } from "react";

/** A reading of live-state.js as React state; undefined until Rust answers. */
export function useReading(reading) {
  const [value, setValue] = useState(undefined);
  useEffect(() => {
    let alive = true;
    const stop = reading.subscribe((next) => { if (alive) setValue(next); });
    reading.refresh().catch(() => {});
    return () => { alive = false; stop(); };
  }, [reading]);
  return value;
}
