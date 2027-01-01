// Reads the shell and more than one place share. The engine's own reads are in lib/engine.ts;
// these two lived with their screens until the shell needed them on every screen.
import { queryOptions } from "@tanstack/react-query";
import { api } from "@/lib/engine";
import type { Harnesses } from "@/lib/harnesses";
import type { Catalog } from "@/lib/harness-catalog";
import type { CoordSessions } from "@/generated/CoordSessions";
import type { HarnessGraph } from "@/generated/HarnessGraph";
import type { LastRunView } from "@/generated/LastRunView";
import type { SetupStatus } from "@/lib/setup";

/** Harnesses, their runs, checkers and proposed changes (Stage H item 14). */
export const harnessesQuery = queryOptions({ queryKey: ["harnesses"], queryFn: () => api<Harnesses>("harnesses"), staleTime: 30_000 });

/**
 * The harness catalog (Stage L L4.1): every harness from the library, the workspace and every
 * source. Under `harnesses`, so whatever refreshes the harnesses refreshes it too.
 */
export const harnessCatalogQuery = queryOptions({ queryKey: ["harnesses", "catalog"], queryFn: () => api<Catalog>("harness_catalog"), staleTime: 30_000 });

/** Workspace setup (D147): its installers, and the changes agents asked for. */
export const setupQuery = queryOptions({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup"), staleTime: 15_000 });

/**
 * Coordination's sessions, read here only for the writes that are paused (Needs you's one row). It
 * goes when Coordination does (D298).
 */
export const coordSessionsQuery = queryOptions({ queryKey: ["coord_sessions"], queryFn: () => api<CoordSessions>("coord_sessions"), staleTime: 5_000, refetchInterval: 15_000 });

/** The agent apps the catalog knows, each with whether it's found on this device. Ports aren't probed. */
export const agentAppsQuery = queryOptions({
  queryKey: ["agent_apps", false],
  queryFn: () => api<{ id: string; label: string; detected: boolean }[]>("agent_apps", { endpoints: false }),
  staleTime: 60_000,
});

/**
 * One harness's diagram, design view (Stage L L4.3, from L4.2's `harness_graph`). Under
 * `harnesses`, so whatever refreshes the harnesses redraws it too.
 */
export const harnessGraphQuery = (id: string) =>
  queryOptions({ queryKey: ["harnesses", "graph", id], queryFn: () => api<HarnessGraph>("harness_graph", { id }), staleTime: 30_000 });

/**
 * One harness's last-run view (Stage L L4.4, SY-42): its runs from the hooks' gate events, newest
 * first, and `run` (else the last) laid onto the diagram's nodes. Refreshed every few seconds, so a
 * run going on shows its new events.
 */
export const harnessLastRunQuery = (id: string, run?: string) =>
  queryOptions({
    queryKey: ["harnesses", "last-run", id, run ?? null],
    queryFn: () => api<LastRunView>("harness_last_run", run ? { id, run } : { id }),
    staleTime: 5_000,
    refetchInterval: 5_000,
  });
