// What Course corrections reads from the service (L3.7, SY-51): each correction with its notice,
// its rule and who has read it. Read-only; undo goes through the proposal's own `undo`.
import { queryOptions } from "@tanstack/react-query";
import type { CorrectionsView } from "@/generated/CorrectionsView";
import { api } from "@/lib/engine";

export const correctionsQuery = queryOptions({ queryKey: ["corrections"], queryFn: () => api<CorrectionsView>("corrections"), staleTime: 30_000, refetchInterval: 60_000 });
