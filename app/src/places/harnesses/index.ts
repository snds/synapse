// Harnesses: the view its address shows. `tab=review` is the review of the harness changes agents
// proposed (the drawn Review, places/harnesses/review); `tab=diagram` is one harness's diagram
// (SY-41, places/harnesses/diagram); `draft` is a harness being made or edited (SY-44,
// places/harnesses/author); everything else is the Harnesses view.
import { createElement } from "react";
import { useSearch } from "@tanstack/react-router";
import { HarnessesView } from "@/components/HarnessesView";
import { ReviewView } from "./review/ReviewView";
import { DiagramView } from "./diagram/DiagramView";
import { AuthorView } from "./author/AuthorView";

export * from "./route";

export function View() {
  const search = useSearch({ from: "/harnesses" });
  if (search.tab === "diagram") return createElement(DiagramView, { harness: search.harness, view: search.view, run: search.run });
  // A harness being made or edited (SY-44, L4.6) is its own page while the address names it.
  if (search.draft) return createElement(AuthorView, { draft: search.draft });
  if (search.tab === "diagram") return createElement(DiagramView, { harness: search.harness });
  return search.tab === "review" ? createElement(ReviewView, { proposal: search.proposal }) : createElement(HarnessesView);
}
