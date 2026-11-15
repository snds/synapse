// Harnesses: the view its address shows. `tab=review` is the review of the harness changes agents
// proposed (the drawn Review, places/harnesses/review); everything else is the Harnesses view.
import { createElement } from "react";
import { useSearch } from "@tanstack/react-router";
import { HarnessesView } from "@/components/HarnessesView";
import { ReviewView } from "./review/ReviewView";

export * from "./route";

export function View() {
  const search = useSearch({ from: "/harnesses" });
  return search.tab === "review" ? createElement(ReviewView, { proposal: search.proposal }) : createElement(HarnessesView);
}
