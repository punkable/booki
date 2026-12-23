/* Surface any runtime error to the app log (diagnostics on the user's machine).
   dock.js imports this first, so it is listening before the other dock
   modules evaluate. */
import { logMessage } from "../api.js";

// The browser says this when a size changes twice in one frame: it is not a
// fault, and it was written at every start.
const HARMLESS = /^ResizeObserver loop/;
window.addEventListener("error", (e) => { if (!HARMLESS.test(e.message)) logMessage("error", `dock: ${e.message}`); });
window.addEventListener("unhandledrejection", (e) =>
  logMessage("error", `dock: unhandled ${e.reason}`)
);
