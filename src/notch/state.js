/* What the notch knows, shared by its parts. Only plain values live here; who
   changes one repaints (see `repaint` in activity.js and presence.js). */
export const root = document.documentElement;
const byId = (id) => document.getElementById(id);
export const pill = byId("notch-pill");
export const toastEl = byId("notch-toast");
export const body = document.body;
export const winApi = window.__TAURI__?.window || null;
export const inTauri = !!winApi;

export const N = {
  // Settings
  hoverTrigger: false, // the pointer alone brings the dock back
  revealDelay: 300, // like the Windows taskbar: brushing past does not open it
  live: { media: true, timer: true, battery: true, volume: true },
  agentsOn: true,
  musicWhilePlaying: false, // music stays on the tab for as long as it plays
  presenceMode: "auto", // "auto", "always" or "edge"
  // A vertical tab has no room for text; only a horizontal one goes live.
  canLive: false,
  canPeek: false, // and opens into the card, with the click trigger

  // Readings
  media: null,
  battery: null, // { level, charging }, or null on a desktop
  capture: { microphone: [], camera: [] },
  tray: [],
  download: null, // { id, title, percent (null: unknown), state, until }
  focusTimers: [], // styles of the Focus widgets with a block
  // Shown for a moment after a change: { ..., until }
  volumeFlash: null,
  chargeFlash: null,
  captureFlash: null,
  mediaPeekUntil: 0,
  mediaSeenAt: 0,

  // What is on the screen
  screen: "free", // "free", "maximized" or "fullscreen"
  place: "desk",
  scene: "desk",
  watching: false, // a video is playing in front

  // What the person is doing
  pointerNear: false,
  nudgeUntil: 0,
  cardOpen: false,
  drag: null,
  dragging: false,
  dropping: false, // files are being dragged over the notch
};

const PAUSED_MEDIA_MS = 60000;
/** A song worth a card: playing, or paused less than a minute ago. */
export function hasRecentMedia(now = Date.now()) {
  const { media } = N;
  return !!(N.live.media && media && (media.title || media.artist) && (media.playing || now - N.mediaSeenAt < PAUSED_MEDIA_MS));
}
export const pausedMediaLeft = (now = Date.now()) => PAUSED_MEDIA_MS - (now - N.mediaSeenAt);

export const toasting = () => body.classList.contains("toast");
