// Harnesses: `/harnesses` with the harness or the run open. `tab` is the view; `tab=review` with
// `proposal` is one harness change under review, an address state rather than a view of its own.
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/harnesses";

/** The views, and the review of one proposal. The first view (Harnesses) is the address with no `tab`. */
export const TABS = ["harnesses", "runs", "checkers", "gates", "review"] as const;
export type Tab = (typeof TABS)[number];

export type Search = { harness?: string; run?: string; tab?: Exclude<Tab, "harnesses">; proposal?: string } & Layers;

/** What a link may say: a view by its name, or `checks`, which is what Checkers was called until 2026-11. */
export type LinkSearch = Omit<Search, "tab"> & { tab?: Tab | "checks" };

export function validateSearch(s: Raw): Search {
  const tab = s.tab === "checks" ? "checkers" : oneOf(s.tab, TABS);
  return {
    harness: str(s.harness),
    run: str(s.run),
    tab: tab === "harnesses" ? undefined : tab,
    proposal: str(s.proposal),
    ...layers(s),
  };
}
