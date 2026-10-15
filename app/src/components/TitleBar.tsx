import { useSyncExternalStore } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IN_APP } from "@/lib/engine";

/**
 * Synapse's title bar, on the pattern Fontface proved. It moves into Unicron with the rest of the
 * interface (D89). On macOS the window has no separate title bar (src-tauri/tauri.macos.conf.json):
 * the close, minimize and zoom buttons sit in the rail's top row, and the app's 52px top row (rail,
 * page header, inspector header) is the title bar. Drag it to move the window; double-click it to zoom. Windows keeps its native frame and
 * the plain layout, and so does a plain browser.
 *
 * Not yet here: Fontface makes the double-click follow macOS's "Double-click a window's title bar
 * to" setting. Reading that setting takes an `unsafe` Core Foundation call, which this repo's
 * lints forbid, so the double-click always zooms (Tauri's default) for now.
 */
export const IS_MAC = typeof navigator !== "undefined" && /Macintosh|Mac OS X/.test(navigator.userAgent);
const OVERLAY = IN_APP && IS_MAC;

// Full screen hides the window buttons, and there's no window to move. The window reports a
// resize when it enters or leaves full screen, so it's checked again after each resize settles.
let fullscreen = false;
let watching = false;
const listeners = new Set<() => void>();

function watchFullscreen() {
  if (watching || !OVERLAY) return;
  watching = true;
  const win = getCurrentWindow();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const check = () =>
    win.isFullscreen().then(
      (now) => {
        if (now === fullscreen) return;
        fullscreen = now;
        for (const notify of listeners) notify();
      },
      () => {},
    );
  check();
  win
    .onResized(() => {
      clearTimeout(timer);
      timer = setTimeout(check, 100);
    })
    .catch(() => {});
}

function subscribe(onChange: () => void) {
  listeners.add(onChange);
  watchFullscreen();
  return () => {
    listeners.delete(onChange);
  };
}

/** True while the app's top row is the window's title bar: in the macOS app, outside full screen. */
export function useTitleBar(): boolean {
  return useSyncExternalStore(subscribe, () => OVERLAY && !fullscreen);
}

/**
 * Spread on a title bar surface. Pressing anywhere inside it moves the window. Tauri leaves
 * buttons, links, inputs, labels and elements with an interactive role alone; mark any other
 * control with NO_DRAG. Adds nothing when `on` is false.
 */
export const dragRegion = (on: boolean) => (on ? { "data-tauri-drag-region": "deep" } : {});

/** For controls Tauri doesn't recognize as clickable, so pressing them never moves the window. */
export const NO_DRAG = { "data-tauri-drag-region": "false" } as const;

/**
 * Inside a dialog's portal, between its backdrop and the dialog itself: the top 52px stay a title
 * bar while the backdrop covers the window, so it can still be moved. Pressing the strip doesn't
 * close the dialog (only a press on the backdrop itself does).
 */
export function DialogDragStrip() {
  const titleBar = useTitleBar();
  if (!titleBar) return null;
  return <div aria-hidden className="fixed inset-x-0 top-0 z-50 h-13" {...dragRegion(true)} />;
}

/** The window buttons follow the app's appearance, not only the OS's (null = follow the OS). */
export function syncWindowTheme(theme: "light" | "dark" | "system") {
  if (!IN_APP) return;
  getCurrentWindow().setTheme(theme === "system" ? null : theme).catch(() => {});
}
