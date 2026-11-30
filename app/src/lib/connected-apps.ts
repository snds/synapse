// Settings › Connected apps (tray design G4): what the service says about Warpcore, in words.

export type ConnectedApps = { warpcore: { here: boolean; remote: boolean; url?: string | null } };

/** The Warpcore row's second line, and whether the two apps are together. */
export function warpcoreWords(w: ConnectedApps["warpcore"] | undefined, name: string): { detail: string; connected: boolean } {
  if (!w) return { detail: "Looking…", connected: false };
  if (w.here) return { detail: "On this computer · shares For you, sign-ins and context for tasks", connected: true };
  if (w.remote) return { detail: "On another computer, through the remote listener · context for tasks", connected: true };
  return { detail: `Not on this computer. ${name} works on its own.`, connected: false };
}
