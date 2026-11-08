import type { UpdateClient, UpdateStatus } from "../lib/updates.ts";

/**
 * Updates in a plain browser: a local build, checked by hand. The first check finds a new build
 * ready, so the rail's badge and Restart to update can be tried; restarting lands up to date.
 * Reload reloads the page. A reload of the page starts over.
 */
export function sampleUpdates(delay = 600): UpdateClient {
  let status: UpdateStatus = {
    version: "0.1.0", channel: "local", enabled: true, off: null, auto_check: true, state: "idle",
    percent: null, offered: null, error: null, link: null, link_why: null, asked: false,
  };
  let checked = false;
  const handlers = new Set<(s: UpdateStatus) => void>();
  const set = (next: Partial<UpdateStatus>) => {
    status = { ...status, ...next };
    for (const h of handlers) h(status);
    return status;
  };
  return {
    status: async () => status,
    check: async () => {
      set({ state: "checking", asked: true, error: null });
      setTimeout(() => {
        set(checked ? { state: "up_to_date" } : { state: "ready", offered: "0.1.0" });
        checked = true;
      }, delay);
      return status;
    },
    restart: async () => set({ state: "up_to_date", offered: null }),
    setAuto: async (on) => set({ auto_check: on }),
    reload: async () => {
      if (typeof location !== "undefined") location.reload();
    },
    onStatus: async (h) => {
      handlers.add(h);
      return () => handlers.delete(h);
    },
  };
}
