// Harnesses: the view its address shows. `tab=review` is the review of the harness changes agents
// proposed (the drawn Review, places/harnesses/review); `tab=diagram` is one harness's diagram
// (SY-41, places/harnesses/diagram); everything else is the Harnesses view.
import { createElement } from "react";
import { useSearch } from "@tanstack/react-router";
import { HarnessesView } from "@/components/HarnessesView";
import { ReviewView } from "./review/ReviewView";
import { DiagramView } from "./diagram/DiagramView";

export * from "./route";

export function View() {
  const search = useSearch({ from: "/harnesses" });
  if (search.tab === "diagram") return createElement(DiagramView, { harness: search.harness, view: search.view, run: search.run });
  return search.tab === "review" ? createElement(ReviewView, { proposal: search.proposal }) : createElement(HarnessesView);
}
