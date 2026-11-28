// The tray's "open at" (G1, G2): a row in the popover opens the main window at its place. The app
// shows the window and sends the place on `sy:tray-open`; the window navigates there.
import { listen } from "@tauri-apps/api/event";
import { IN_APP } from "./engine";

/** The event the app sends with the place a tray row opens. */
export const TRAY_OPEN = "sy:tray-open";

export type TrayOpen = { to: string; search?: Record<string, string> };

/** Calls `go` for each place the tray opens. Nothing happens in a plain browser. */
export function followTrayOpen(go: (to: string, search: Record<string, string>) => void): void {
  if (!IN_APP) return;
  void listen<TrayOpen>(TRAY_OPEN, (e) => go(e.payload.to, e.payload.search ?? {}));
}
