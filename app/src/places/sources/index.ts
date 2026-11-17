// Sources (Stage L item L2.9, D247): the view its address shows. `source` is one source's page
// (SY-22); otherwise `tab` picks the list (SY-20, with SY-21 over it), the order of preference
// (SY-23), the overlaps (SY-24) or the listener's inbox (SY-25). The adopt gate (SY-26) is drawn
// by the shell and opened from here with `openAdoptGate`.
import { createElement } from "react";
import { useSearch } from "@tanstack/react-router";
import { InboxView } from "./InboxView";
import { OrderView } from "./OrderView";
import { OverlapsView } from "./OverlapsView";
import { SourceDetail } from "./SourceDetail";
import { SourcesList } from "./SourcesList";

export * from "./route";

export function View() {
  const search = useSearch({ from: "/sources" });
  if (search.source) return createElement(SourceDetail, { id: search.source });
  switch (search.tab) {
    case "order":
      return createElement(OrderView);
    case "overlaps":
      return createElement(OverlapsView);
    case "listener":
      return createElement(InboxView);
    default:
      return createElement(SourcesList);
  }
}
