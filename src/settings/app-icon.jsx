/* An app's icon, read when it comes into view; its initial until then. */
import React, { useEffect, useRef, useState } from "react";
import { dock } from "../api.js";

export function AppIcon({ path, name, revision }) {
  const [src, setSrc] = useState(null);
  const ref = useRef(null);
  useEffect(() => {
    let alive = true;
    setSrc(null);
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      if (path) dock.appIcon(path).then((uri) => { if (alive) setSrc(uri); }).catch(() => {});
    }, { root: ref.current?.closest(".settings-main") || null, rootMargin: "400px 0px" });
    if (ref.current) observer.observe(ref.current);
    return () => { alive = false; observer.disconnect(); };
  }, [path, revision]);
  return <span className="app-library-icon" ref={ref}>{src ? <img src={src} alt="" onError={() => setSrc(null)} />
    : <span className="app-library-monogram" aria-hidden="true">{(name || "?").trim().charAt(0).toUpperCase()}</span>}</span>;
}
