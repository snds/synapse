// What Findings and the weekly digest read from the service (L7.2). The scheduled lint updates
// them once a minute at most, and its `finding` and `digest` events refresh them at once.
import { queryOptions } from "@tanstack/react-query";
import type { DigestView } from "@/generated/DigestView";
import type { FindingsView } from "@/generated/FindingsView";
import { api } from "@/lib/engine";

export const findingsQuery = queryOptions({ queryKey: ["findings"], queryFn: () => api<FindingsView>("findings"), staleTime: 30_000, refetchInterval: 60_000 });
export const digestQuery = queryOptions({ queryKey: ["digest"], queryFn: () => api<DigestView>("digest"), staleTime: 30_000, refetchInterval: 60_000 });

/** Settings: send everything live (D267), read by the service as `findings.all_live`. */
export const ALL_LIVE = "findings.all_live";
