/* A WinUI MenuFlyout behind a button, or at the pointer. It is drawn over the
   page, so a list that scrolls never cuts it, and turns up when there is no
   room below. */
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./ui.jsx";

/** `items`: `{ icon, label, run, danger, disabled, checked }`, or null for a line.
 *  `at` is the button's rectangle, or a point. */
export function MenuList({ items, at, label, onClose }) {
  const ref = useRef(null);
  const [place, setPlace] = useState({ left: 0, top: 0, visibility: "hidden" });
  useLayoutEffect(() => {
    const { offsetWidth: w, offsetHeight: h } = ref.current;
    const left = at.width ? at.right - w : at.left;
    const below = at.bottom + 4;
    setPlace({ left: Math.max(8, Math.min(left, innerWidth - w - 8)), top: below + h > innerHeight - 8 ? Math.max(8, at.top - h - 4) : below });
    ref.current.querySelector('[role^="menuitem"]:not(:disabled)')?.focus();
  }, [at]);
  useEffect(() => {
    const away = (event) => { if (!ref.current?.contains(event.target)) onClose(false); };
    const key = (event) => {
      const list = [...ref.current.querySelectorAll('[role^="menuitem"]:not(:disabled)')];
      const index = list.indexOf(document.activeElement);
      const to = { ArrowDown: (index + 1) % list.length, ArrowUp: (index + list.length - 1) % list.length, Home: 0, End: list.length - 1 }[event.key];
      if (event.key === "Escape" || event.key === "Tab") { event.preventDefault(); event.stopPropagation(); onClose(true); }
      else if (to != null) { event.preventDefault(); event.stopPropagation(); list[to]?.focus(); }
    };
    const gone = () => onClose(false);
    document.addEventListener("pointerdown", away, true); document.addEventListener("keydown", key, true);
    window.addEventListener("blur", gone); window.addEventListener("resize", gone); document.addEventListener("wheel", gone, { passive: true });
    return () => {
      document.removeEventListener("pointerdown", away, true); document.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", gone); window.removeEventListener("resize", gone); document.removeEventListener("wheel", gone);
    };
  }, [onClose]);
  return createPortal(<div ref={ref} className="menu-list" role="menu" aria-label={label} style={place}>
    {items.map((item, index) => item ? <button key={item.label} type="button" role={item.checked == null ? "menuitem" : "menuitemradio"} aria-checked={item.checked ?? undefined}
      className={item.danger ? "menu-danger" : undefined} disabled={item.disabled} onClick={() => { onClose(false); item.run(); }}><Icon name={item.icon} /><span>{item.label}</span></button>
      : <div key={`line-${index}`} role="separator" />)}
  </div>, document.body);
}

export function Menu({ label, icon, items, iconOnly = false }) {
  const [at, setAt] = useState(null);
  const button = useRef(null);
  const close = useRef((back) => { setAt(null); if (back) button.current?.focus(); });
  return <>
    <button ref={button} type="button" className={iconOnly ? "button button-subtle icon-button" : "button"} aria-label={iconOnly ? label : undefined} title={iconOnly ? label : undefined}
      aria-haspopup="menu" aria-expanded={!!at} onClick={() => setAt(at ? null : button.current.getBoundingClientRect())}>
      <Icon name={icon} />{!iconOnly && <>{label}<Icon name="chevron-down" /></>}
    </button>
    {at && <MenuList items={items} at={at} label={label} onClose={close.current} />}
  </>;
}
