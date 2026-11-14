import { useSyncExternalStore } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IN_APP } from "@/lib/engine";

/**
 * Synapse's title bar, on the pattern Fontface proved. It moves into Unicron with the rest of the
 * interface (D89). On macOS the window has no separate title bar (src-tauri/tauri.macos.conf.json):
 * the close, minimize and zoom buttons sit over the sidebar's first row, and the app's 64px top row
 * (the sidebar's lockup row and the status line) is the title bar. The lockup starts after the
 * buttons, and in the rail the mark sits under them (src/shell/Sidebar.tsx). Drag the row to move
 * the window; double-click it to zoom. Windows keeps its native frame and the plain layout, and so
 * does a plain browser.
 *
 * While a dialog, sheet or the palette is open, its backdrop would cover the top row. Each one
 * passes TitleBarDragStrip as Unicron's `beforeContent` (snds/unicron#7, ui 0.5), so the window
 * still moves.
 *
 * Not yet here:
 * - Fontface makes the double-click follow macOS's "Double-click a window's title bar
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

/**
 * The drag strip over a dialog's backdrop, while the app's own row is the title bar. Pass it as
 * `beforeContent` to DialogContent, SheetContent and AdaptiveSheetContent. A press on it doesn't
 * dismiss the dialog. Null on the web, on Windows and in full screen.
 */
export function TitleBarDragStrip() {
  const own = useTitleBar();
  if (!own) return null;
  return <div aria-hidden className="fixed inset-x-0 top-0 z-50 h-16" data-tauri-drag-region="deep" />;
}

/** For controls Tauri doesn't recognize as clickable, so pressing them never moves the window. */
export const NO_DRAG = { "data-tauri-drag-region": "false" } as const;

/** The window buttons follow the app's appearance, not only the OS's: stone is the light window, graphite the dark one (null = follow the OS). */
export function syncWindowTheme(theme: "light" | "dark" | "system") {
  if (!IN_APP) return;
  getCurrentWindow().setTheme(theme === "system" ? null : theme).catch(() => {});
}
