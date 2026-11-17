// The Sources place's reads, and its one way to change anything: every change to sources.lock is
// saved as a proposal (`sources_*` in crates/sy-service/src/sources.rs). A saved proposal says so
// in a toast whose one action opens it for review (SY-04).
import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import { api, type SavedProposal } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import type { IndexItem } from "@/generated/IndexItem";
import type { InboxEntry } from "@/generated/InboxEntry";
import type { SourceDetail } from "@/generated/SourceDetail";
import type { SourcesList } from "@/generated/SourcesList";
import type { OverlapsAnswer } from "@/lib/sources";
import { useOpenPeek } from "@/shared/peek/open";

export const sourcesListQuery = queryOptions({ queryKey: ["sources", "list"], queryFn: () => api<SourcesList>("sources_list"), staleTime: 15_000 });

export const sourceQuery = (id: string) =>
  queryOptions({ queryKey: ["sources", "source", id], queryFn: () => api<SourceDetail>("sources_source", { source: id }), staleTime: 15_000 });

export const inboxQuery = queryOptions({
  queryKey: ["sources", "inbox"],
  queryFn: () => api<{ entries: InboxEntry[]; unread: number }>("sources_inbox"),
  staleTime: 15_000,
});

export const overlapsQuery = queryOptions({ queryKey: ["sources", "overlaps"], queryFn: () => api<OverlapsAnswer>("sources_overlaps"), staleTime: 30_000 });

export const kindItemsQuery = (kind: string) =>
  queryOptions({ queryKey: ["sources", "items", kind], queryFn: () => api<IndexItem[]>("sources_items", { kind }), staleTime: 30_000 });

/** An item's text where its source's last listing left it (no network, no copy). */
export const itemFileQuery = (source: string, item: string) =>
  queryOptions({
    queryKey: ["sources", "file", source, item],
    queryFn: () => api<{ path: string; text: string }>("sources_file", { source, item }),
    staleTime: 60_000,
    retry: false,
  });

type Proposed = { proposal: SavedProposal | null };

/**
 * A change to sources.lock, saved as a proposal. The toast names it and opens it for review; a
 * change that changes nothing says so. Sources' reads and the proposals list refresh.
 */
export function usePropose() {
  const queries = useQueryClient();
  const openPeek = useOpenPeek();
  return useMutation({
    mutationFn: ({ method, params }: { method: string; params: unknown }) => api<Proposed>(method, params),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      void queries.invalidateQueries({ queryKey: ["sources"] });
      const p = r.proposal;
      if (!p) {
        toast("Nothing to change.");
        return;
      }
      toast(`Saved for review: ${p.title}.`, { action: { label: "Review", onClick: () => openPeek("proposal", p.id) } });
    },
    onError: (e) => toast.error(errorText(e)),
  });
}
