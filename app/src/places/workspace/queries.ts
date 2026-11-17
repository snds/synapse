// What the Workspace place reads from the service (Stage L item L3.10). Reads only; every change
// it offers is a saved proposal, reviewed under Checks › Fixes before anything is written.
import { queryOptions } from "@tanstack/react-query";
import type { DirectionsCheck } from "@/generated/DirectionsCheck";
import type { ItemDirections } from "@/generated/ItemDirections";
import type { SummaryFolder } from "@/generated/SummaryFolder";
import type { WorkspaceItem } from "@/generated/WorkspaceItem";
import type { WorkspaceItems } from "@/generated/WorkspaceItems";
import type { WorkspaceStructure } from "@/generated/WorkspaceStructure";
import { api } from "@/lib/engine";

/** SY-30's tree and filter: each kind's count, each source, the knowledge folders. */
export const structureQuery = queryOptions({
  queryKey: ["workspace_structure"],
  queryFn: () => api<WorkspaceStructure>("workspace_structure"),
  staleTime: 30_000,
});

/** SY-30's table: one kind's rows (one folder's, when a folder is chosen), each with its summary's state. */
export const itemsQuery = (kind: string, folder?: string) =>
  queryOptions({
    queryKey: ["workspace_items", kind, folder ?? ""],
    queryFn: () => api<WorkspaceItems>("workspace_items", { kind, ...(folder ? { folder } : {}) }),
    staleTime: 30_000,
  });

/** SY-31: one item's facts (source, validity, contradicts, its summary). */
export const itemQuery = (source: string, path: string) =>
  queryOptions({
    queryKey: ["workspace_item", source, path],
    queryFn: () => api<WorkspaceItem>("workspace_item", { source, path }),
    staleTime: 30_000,
  });

/** SY-31: what an agent reads for the item, in order (L3.4). Only the workspace's own items have one. */
export const directionsQuery = (path: string) =>
  queryOptions({
    queryKey: ["directions_item", path],
    queryFn: () => api<ItemDirections>("directions_item", { item: path }),
    staleTime: 30_000,
  });

/** The route files on disk against the workspace now (X8): which steps moved or changed. */
export const directionsCheckQuery = queryOptions({
  queryKey: ["directions_check"],
  queryFn: () => api<DirectionsCheck & { fails: boolean }>("directions_check"),
  staleTime: 30_000,
});

/** SY-32: every folder's summaries and their freshness (L3.3). */
export const summariesQuery = queryOptions({
  queryKey: ["summaries_list"],
  queryFn: () => api<{ folders: SummaryFolder[]; notes: string[]; fails: boolean }>("summaries_list"),
  staleTime: 30_000,
});

/** Every read this place keeps, to read again after a proposal is saved or applied. */
export const WORKSPACE_KEYS = ["workspace_structure", "workspace_items", "workspace_item", "directions_item", "directions_check", "summaries_list"];
