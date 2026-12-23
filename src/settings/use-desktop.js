/* The desktop of the dock's monitor, as a CSS background: every small picture
   of a screen in Settings stands on it. Rust hands over a small copy. */
import { useEffect, useState } from "react";
import { dock } from "../api.js";
import { onLookChange } from "../system-look.js";

export function useDesktop() {
  const [desk, setDesk] = useState(null);
  useEffect(() => {
    let alive = true;
    const look = () => dock.desktopPicture().then((picture) => { if (alive && picture) setDesk(picture); }).catch(() => {});
    look();
    const stop = onLookChange(look);
    return () => { alive = false; stop(); };
  }, []);
  return desk;
}
