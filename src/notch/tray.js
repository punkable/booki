/* Files left on the notch. Dragging files over it opens two places to drop
   them: keep them here, or go on to the dock. Later the card shows them, to
   drag out into another app. Rust keeps the list (file_tray.rs). */
import { dock as dockApi, emitSendFiles, invoke, onFileDrop } from "../api.js";
import { partner, partnerNow } from "../partners.js";
import { icon } from "../icons.js";
import { t } from "../i18n.js";
import { trayState } from "../live-state.js";
import { N, body, pill } from "./state.js";
import { repaint } from "./activity.js";
import { AGENTS_PX, closeCard, closeIfEmpty, paintCard, showsAgents } from "./card.js";
import { nudgePresence, paintPresence } from "./presence.js";
import { followMorph, scheduleHitReport } from "./surface.js";

const list = document.getElementById("nc-files");
const keep = document.getElementById("nd-keep");
const toDock = document.getElementById("nd-dock");
const SHOWN = 6;
const ROW_PX = 48;
const DOCK_AFTER_MS = 350;

const on = () => N.canLive && N.live.tray !== false;
const remove = (paths) => invoke("tray_remove", { paths }).then((files) => setTray(files)).catch(() => {});

let ours = false; // the files being dragged came from this tray
function draggable(el, paths, image) {
  el.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const from = [event.clientX, event.clientY];
    const stop = new AbortController();
    const { signal } = stop;
    window.addEventListener("pointermove", async (move) => {
      if (Math.hypot(move.clientX - from[0], move.clientY - from[1]) < 6) return;
      stop.abort();
      el.dataset.dragged = "true";
      setTimeout(() => delete el.dataset.dragged, 400);
      ours = true;
      const moved = paths();
      const end = await dockApi.dragOutFiles(moved, image?.());
      // Dropped somewhere else: they have arrived, so they leave the tray.
      if (end === "Dropped" && ours !== "back") await remove(moved);
      ours = false;
    }, { signal });
    for (const end of ["pointerup", "pointercancel"]) window.addEventListener(end, () => stop.abort(), { signal });
  });
}

function fileButton(file, index) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "nc-file";
  button.style.setProperty("--i", index);
  button.title = file.name;
  button.setAttribute("aria-label", file.name);
  button.innerHTML = icon(file.folder ? "folder" : "file");
  const picture = file.folder ? dockApi.appIcon(file.path) : dockApi.fileThumbnail(file.path).then((src) => src || dockApi.appIcon(file.path));
  Promise.resolve(picture).then((src) => {
    if (!src || !button.isConnected) return;
    const image = document.createElement("img");
    image.alt = ""; image.draggable = false; image.src = src;
    button.replaceChildren(image);
  }).catch(() => {});
  button.addEventListener("click", (event) => {
    event.stopPropagation();
    if (!button.dataset.dragged) dockApi.launch(file.path, []).catch(() => {});
  });
  button.addEventListener("keydown", (event) => {
    if (event.key !== "Delete" && event.key !== "Backspace") return;
    event.preventDefault();
    event.stopPropagation();
    void remove([file.path]);
  });
  draggable(button, () => [file.path], () => button.querySelector("img")?.src);
  return button;
}

function paintFiles() {
  const paths = () => N.tray.map((file) => file.path);
  const all = document.createElement("button");
  all.type = "button"; all.className = "nc-files-all";
  all.innerHTML = icon("grip");
  all.append(String(N.tray.length));
  all.title = t("notch.trayAll");
  all.setAttribute("aria-label", t("notch.trayAll"));
  all.addEventListener("click", (event) => event.stopPropagation());
  draggable(all, paths);
  const clear = document.createElement("button");
  clear.type = "button"; clear.className = "nc-files-clear";
  clear.innerHTML = icon("x");
  clear.title = t("notch.trayClear");
  clear.setAttribute("aria-label", t("notch.trayClear"));
  clear.addEventListener("click", (event) => { event.stopPropagation(); void remove(paths()); });
  const sends = partnerNow("blip").installed;
  const send = document.createElement("button");
  send.type = "button"; send.className = "nc-files-send";
  send.innerHTML = icon("send");
  send.title = t("blip.send");
  send.setAttribute("aria-label", t("blip.send"));
  send.addEventListener("click", (event) => { event.stopPropagation(); closeCard(); void emitSendFiles(paths()); });
  // One place fewer for files when there is a button to send them.
  list.replaceChildren(all, ...N.tray.slice(0, SHOWN - (sends ? 1 : 0)).map(fileButton), ...(sends ? [send] : []), clear);
}

let room = 0;
function setTray(files) {
  const before = N.tray.map((file) => file.path).join("\n");
  N.tray = Array.isArray(files) ? files : [];
  const now = N.tray.map((file) => file.path).join("\n");
  if (before !== now) {
    paintFiles();
    if (N.tray.length) partner("blip").then(({ installed }) => { if (installed !== !!list.querySelector(".nc-files-send") && N.tray.length) paintFiles(); });
  }
  makeRoom();
  repaint();
  if (N.cardOpen) { paintCard(); closeIfEmpty(); }
}
/** The window holds more rows only while there is something for them. */
export function makeRoom() {
  const wanted = (on() && N.tray.length ? ROW_PX : 0) + (N.canPeek && showsAgents() ? AGENTS_PX : 0);
  if (wanted === room) return;
  room = wanted;
  invoke("notch_room", { height: wanted }).catch(() => {});
}

let towardsDock = null;
function aim(position) {
  const x = (position?.x ?? 0) / (window.devicePixelRatio || 1);
  const edge = toDock.getBoundingClientRect();
  const dock = !!position && x >= edge.left;
  toDock.classList.toggle("is-over", dock);
  keep.classList.toggle("is-over", !dock);
  if (!dock) { clearTimeout(towardsDock); towardsDock = null; return; }
  // Staying there a moment brings the dock out, to drop on one of its apps.
  towardsDock ??= setTimeout(() => { leave(); invoke("notch_reveal").catch(() => {}); }, DOCK_AFTER_MS);
}
function enter(position) {
  if (ours) return;
  // Without room for two places, files go straight on to the dock.
  if (!on()) { invoke("notch_reveal").catch(() => {}); return; }
  closeCard();
  N.dropping = true;
  document.getElementById("nd-keep-text").textContent = t("notch.trayKeep");
  document.getElementById("nd-dock-text").textContent = t("notch.trayDock");
  body.classList.add("dropping");
  paintPresence();
  followMorph();
  aim(position);
}
function leave() {
  clearTimeout(towardsDock);
  towardsDock = null;
  if (!N.dropping) return;
  N.dropping = false;
  body.classList.remove("dropping");
  paintPresence();
  scheduleHitReport();
  followMorph();
}
onFileDrop({
  onEnter: enter,
  onOver: (position) => { if (N.dropping) aim(position); },
  onLeave: leave,
  onDrop: async (paths, position) => {
    if (ours) { ours = "back"; return; }
    if (!N.dropping) return;
    aim(position);
    leave();
    if (!paths.length) return;
    try { setTray(await invoke("tray_add", { paths })); } catch (_) { return; }
    pill.classList.remove("caught"); void pill.offsetWidth; pill.classList.add("caught");
    nudgePresence();
  },
});
keep.querySelector(".nd-icon").innerHTML = icon("tray");
toDock.querySelector(".nd-icon").innerHTML = icon("app");

trayState.subscribe(setTray);
