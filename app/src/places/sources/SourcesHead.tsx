// The top of the Sources place: its head and its four views as line tabs, the same on every view
// (SY-20, SY-23, SY-24, SY-25). A source's own page (SY-22) has a head of its own.
import { useQuery } from "@tanstack/react-query";
import { formatNavCount } from "@unicron/ui";
import { PlaceHead, type PlaceHeadProps } from "@/shared/PlaceHead";
import { ViewsRow } from "@/shared/list-detail";
import { inboxQuery, sourcesListQuery } from "./queries";
import type { Tab } from "./route";

export function SourcesHead({ overline, title, meta, actions, waiting }: Pick<PlaceHeadProps, "title" | "meta" | "actions" | "waiting"> & { overline?: string }) {
  const list = useQuery(sourcesListQuery).data;
  const inbox = useQuery(inboxQuery).data;
  const views: { id: Tab; label: string; count?: number }[] = [
    { id: "sources", label: "Sources", count: list?.sources.length },
    { id: "order", label: "Order" },
    { id: "overlaps", label: "Overlaps", count: list?.overlaps_open || undefined },
    { id: "listener", label: "Listener", count: inbox?.unread || undefined },
  ];
  return (
    <PlaceHead
      overline={overline ?? (list ? `Sources // ${formatNavCount(list.sources.length)}` : "Sources")}
      title={title}
      meta={meta}
      actions={actions}
      waiting={waiting}
      below={<ViewsRow label="Sources' views" views={views} clears={["source", "show", "kind", "overlap", "entry", "inbox", "connect"]} />}
    />
  );
}
