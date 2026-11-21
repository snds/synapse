// A new workspace's last mile (X16 fixes): where it goes by default, the system's folder picker,
// and opening it once it is written, so the person lands on its Overview with it already in the
// workspace menu.
import { invoke } from "@tauri-apps/api/core";
import type { QueryClient } from "@tanstack/react-query";
import { IN_APP, api, overviewQuery } from "@/lib/engine";
import type { Overview } from "@/generated/Overview";

/** `create_dest`: the home folder, and the first free folder for a new workspace in it. */
export type CreateDest = { home: string; dest: string };
export const createDestQuery = { queryKey: ["create_dest"], queryFn: () => api<CreateDest>("create_dest"), staleTime: 60_000 };

/**
 * The system's folder picker, starting in `start`, with a button to make a new folder. The folder
 * chosen, or null when the person cancels or there is no picker (a plain browser).
 */
export async function pickFolder(start?: string): Promise<string | null> {
  if (!IN_APP) return null;
  return invoke<string | null>("pick_folder", { start: start ?? null });
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/**
 * Makes a workspace this device knows the open one: a just-written one, or one picked in the
 * workspace menu. The service restarts to open it, so this waits
 * until it answers with the new folder (within `limit` ms), then refreshes the menu and Overview.
 */
export async function openWorkspace(queries: QueryClient, path: string, limit = 20_000): Promise<void> {
  const r = await api<{ path: string; restarting?: boolean } | unknown[]>("workspace_open", { path });
  if (!Array.isArray(r) && r.restarting) {
    const until = Date.now() + limit;
    for (;;) {
      await wait(400);
      try {
        const o = await api<Overview>("overview");
        if (o.workspace === path) break;
      } catch {
        // The service is starting again.
      }
      if (Date.now() > until) throw new Error("the service didn't open the new workspace in time");
    }
  }
  await Promise.all([queries.invalidateQueries({ queryKey: ["workspaces"] }), queries.invalidateQueries({ queryKey: overviewQuery.queryKey })]);
}
