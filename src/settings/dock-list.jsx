/* The dock as a list, in its real order. Rows are dragged with the pointer or
   moved with Alt and the arrows; groups unfold in place, so an app goes in or
   out of one in the same gesture. */
import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n.js";
import { icon } from "../icons.js";
import { WIDGET_GLYPHS, WIDGET_META, canonicalWidget } from "../widgets-meta.js";
import { PreviewPin } from "./dock-preview.jsx";
import { dropAt } from "./dock-list-model.js";
import { MenuList } from "./menu.jsx";
import { kindLabel, pinLabel } from "./pin-names.js";
import { Icon } from "./ui.jsx";

const INSET = 40; // how far in a group's own rows start, as in settings.css
const REST_MS = 650; // resting on a closed group unfolds it

export function PinFace({ item, size = 32 }) {
  if (item.kind !== "widget") return <PreviewPin item={item} size={size} gap={4} />;
  const type = canonicalWidget(item.widget);
  return <span className="pin-face-widget" style={{ "--widget-accent": item.style?.color || WIDGET_META[type]?.accent, width: size, height: size }} dangerouslySetInnerHTML={{ __html: icon(WIDGET_GLYPHS[type] || "sparkles") }} />;
}

/** Follows the pointer from a row and says where it would drop. */
function useDrag({ list, rows, root, chosen, onMove, setOpen }) {
  const [drag, setDrag] = useState(null); // { ids, item, to }
  const ghost = useRef(null);
  const now = useRef({}); now.current = { rows, root, chosen, onMove, setOpen };
  const stop = useRef(null);
  useEffect(() => () => stop.current?.(), []);
  const start = (event, item) => {
    if (event.button !== 0 || event.target.closest("input, .dock-row-menu, .dock-row-fold, .dock-row-off")) return;
    const from = { x: event.clientX, y: event.clientY };
    const { chosen: picked } = now.current;
    const ids = picked.includes(item.id) ? picked : [item.id];
    const page = list.current.closest(".settings-main");
    let to = null, moving = false, frame = 0, rest = 0, at = from;
    const look = () => {
      const { rows: all, root: group } = now.current;
      const boxes = [...list.current.querySelectorAll("[data-pin-id]")].map((el) => el.getBoundingClientRect());
      const box = list.current.getBoundingClientRect();
      const next = dropAt(all.map((row, index) => ({ ...row, top: boxes[index]?.top ?? 0, bottom: boxes[index]?.bottom ?? 0 })),
        { x: at.x - box.left, y: at.y, inset: INSET, ids, group: item.kind === "group", root: group });
      if (JSON.stringify(next) !== JSON.stringify(to)) {
        if (next?.into !== to?.into) {
          clearTimeout(rest);
          if (next?.into) rest = setTimeout(() => now.current.setOpen?.(next.into, true), REST_MS);
        }
        to = next; setDrag({ ids, item, to });
      }
      if (ghost.current) ghost.current.style.translate = `${at.x + 12}px ${at.y - 20}px`;
    };
    // Held near an edge, the page follows.
    const scroll = () => {
      const box = page.getBoundingClientRect();
      const speed = at.y < box.top + 56 ? -10 : at.y > box.bottom - 56 ? 10 : 0;
      if (speed) { page.scrollTop += speed; look(); }
      frame = requestAnimationFrame(scroll);
    };
    const move = (e) => {
      at = { x: e.clientX, y: e.clientY };
      if (!moving) {
        if (Math.hypot(at.x - from.x, at.y - from.y) < 5) return;
        moving = true; document.body.classList.add("is-dragging-row");
        frame = requestAnimationFrame(scroll);
      }
      look();
    };
    const end = (drop) => {
      off.abort(); clearTimeout(rest); cancelAnimationFrame(frame); stop.current = null;
      document.body.classList.remove("is-dragging-row");
      if (!moving) return;
      setDrag(null);
      // The click that ends a drag is not a click on the row.
      const swallow = (e) => { e.stopPropagation(); e.preventDefault(); };
      window.addEventListener("click", swallow, true);
      setTimeout(() => window.removeEventListener("click", swallow, true), 0);
      if (drop && to) now.current.onMove(ids, to);
    };
    const off = new AbortController();
    const on = { signal: off.signal };
    stop.current = () => end(false);
    window.addEventListener("pointermove", move, on);
    window.addEventListener("pointerup", () => end(true), on);
    window.addEventListener("pointercancel", () => end(false), on);
    window.addEventListener("blur", () => end(false), on);
    window.addEventListener("keydown", (e) => { if (e.key === "Escape" && moving) { e.preventDefault(); e.stopPropagation(); end(false); } }, { ...on, capture: true });
  };
  return { drag, ghost, start };
}

/** `rows` from listRows. `root` is the group whose page this is.
 *  `menuFor(item, groupId)` gives a row's actions. */
export function DockList({ rows, root = null, label, chosen, setChosen, openIds, setOpen, missing, selecting, still = false, menuFor, onOpen, onMove, onStep, onRemove }) {
  const list = useRef(null);
  const [menu, setMenu] = useState(null); // { item, groupId, at }
  const { drag, ghost, start } = useDrag({ list, rows, root, chosen, onMove, setOpen });
  const closeMenu = useRef((back) => setMenu((open) => { if (back) list.current?.querySelector(`[data-pin-id="${CSS.escape(open?.item.id || "")}"] .dock-row-main`)?.focus(); return null; }));
  const focusRow = (from, by) => {
    const all = [...list.current.querySelectorAll(".dock-row-main")];
    all[all.indexOf(from) + by]?.focus();
  };
  const key = (event, item) => {
    const by = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (by) { event.preventDefault(); if (event.altKey) onStep(item, by); else focusRow(event.currentTarget, by); }
    else if (event.key === "Delete") { event.preventDefault(); focusRow(event.currentTarget, 1); onRemove(item); }
    else if (item.kind === "group" && setOpen && ["ArrowRight", "ArrowLeft"].includes(event.key)) { event.preventDefault(); setOpen(item.id, event.key === "ArrowRight"); }
  };
  // As in Explorer: Ctrl adds one, Shift reaches from the last one chosen.
  const pick = (event, item) => {
    // The second of a double click lands on the page the first one opened.
    if (event.detail > 1 && !selecting) return;
    const last = rows.findIndex((row) => row.item.id === chosen.at(-1)), here = rows.findIndex((row) => row.item.id === item.id);
    if (event.shiftKey && last >= 0) setChosen([...new Set([...chosen, ...rows.slice(Math.min(last, here), Math.max(last, here) + 1).map((row) => row.item.id)])]);
    else if (selecting || event.ctrlKey || event.shiftKey) setChosen(chosen.includes(item.id) ? chosen.filter((id) => id !== item.id) : [...chosen, item.id]);
    else onOpen(item);
  };
  const mark = drag?.to && !drag.to.into ? drag.to : null;
  const line = (index) => mark?.line === index && <span className="dock-drop-line" data-inside={(!!mark.groupId && !root) || undefined} aria-hidden="true" />;
  return <>
    <ol ref={list} className="dock-list" aria-label={label} data-selecting={selecting || undefined} data-still={still || undefined}>
      {rows.map(({ item, groupId }, index) => {
        const name = pinLabel(item), open = !!openIds?.has(item.id), on = chosen.includes(item.id);
        return <li key={item.id} data-pin-id={item.id} data-kind={item.kind} data-inside={(!!groupId && !root) || undefined} data-chosen={on || undefined}
          data-moving={drag?.ids.includes(item.id) || undefined} data-into={(drag?.to?.into === item.id) || undefined}
          onPointerDown={still ? undefined : (event) => start(event, item)}
          onContextMenu={(event) => { event.preventDefault(); event.stopPropagation(); setMenu({ item, groupId, at: { left: event.clientX, right: event.clientX, top: event.clientY, bottom: event.clientY } }); }}>
          {line(index)}
          <Icon name="grip" className="dock-row-grip" />
          <input type="checkbox" aria-label={`${t("premium.selectApp")}: ${name}`} checked={on} onChange={(event) => setChosen(event.target.checked ? [...chosen, item.id] : chosen.filter((id) => id !== item.id))} />
          <button type="button" className="dock-row-main" aria-label={name} aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown Delete" onClick={(event) => pick(event, item)} onKeyDown={(event) => key(event, item)}>
            <span className="dock-row-face"><PinFace item={item} /></span>
            <span className="dock-row-name">{name}</span>
            {missing?.has(item.id) && <span className="dock-row-missing"><Icon name="alert" />{t("library.missing")}</span>}
            {item.kind === "group" && <span className="dock-row-kind">{kindLabel(item)}</span>}
          </button>
          {item.kind === "group" && setOpen && <button type="button" className="icon-button button-subtle dock-row-fold" aria-expanded={open} aria-label={t(open ? "library.fold" : "library.unfold").replace("{name}", () => name)} onClick={() => setOpen(item.id, !open)}><Icon name="chevron-down" /></button>}
          <button type="button" className="icon-button button-subtle dock-row-off" tabIndex={-1} aria-label={`${t("apps.remove")}: ${name}`} title={t("apps.remove")} onClick={() => onRemove(item)}><Icon name="x" /></button>
          <button type="button" className="icon-button button-subtle dock-row-menu" aria-haspopup="menu" aria-label={`${t("library.more")}: ${name}`} title={t("library.more")} onClick={(event) => setMenu({ item, groupId, at: event.currentTarget.getBoundingClientRect() })}><Icon name="more" /></button>
          {index === rows.length - 1 && line(rows.length)}
        </li>;
      })}
    </ol>
    {menu && <MenuList items={menuFor(menu.item, menu.groupId)} at={menu.at} label={pinLabel(menu.item)} onClose={closeMenu.current} />}
    {drag && createPortal(<div ref={ghost} className="dock-row-ghost" aria-hidden="true"><PinFace item={drag.item} size={24} /><span>{drag.ids.length > 1 ? t("library.selected").replace("{n}", () => String(drag.ids.length)) : pinLabel(drag.item)}</span></div>, document.body)}
  </>;
}
