// Harnesses: `/harnesses` with the harness or the run open. `tab` is the view; `tab=review` with
// `proposal` is one harness change under review, an address state rather than a view of its own.
// `tab=diagram` with `harness` is that harness's diagram (SY-41, L4.3), another address state;
// `view=last-run` shows its last run (SY-42, L4.4), and `run` picks another of its runs. `node` is
// the diagram's chosen node, whose side panel shows (SY-41 L4.7; a blocked gate's is SY-43, L4.5).
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/harnesses";

/**
 * The views, the review of one proposal, and one harness's diagram. The first view (Harnesses) is
 * the address with no `tab`.
 */
export const TABS = ["harnesses", "runs", "checkers", "gates", "review", "diagram"] as const;
export type Tab = (typeof TABS)[number];

/** The catalog's kind filter (SY-40): one group of harnesses. No `show` is all of them. */
export const SHOWS = ["output", "domain", "role", "own"] as const;

/**
 * `harness` is a harness by its id; `from` names its source when the open copy isn't the one the
 * gate uses (the same id can be in the library, the workspace and a source).
 */
/** The diagram's views (D248): Design is the address with no `view`; `last-run` is SY-42 (L4.4). */
export const VIEWS = ["last-run"] as const;

export type Search = { harness?: string; from?: string; run?: string; tab?: Exclude<Tab, "harnesses">; proposal?: string; show?: (typeof SHOWS)[number]; view?: (typeof VIEWS)[number] } & Draft & Chosen & Layers;
/** A harness being made or edited (SY-44, L4.6): the service's draft, by its id. */
export type Draft = { draft?: string };
/** The diagram's chosen node, by its id (`gate:c4`): its side panel shows (L4.7, L4.5). */
export type Chosen = { node?: string };

/** What a link may say: a view by its name, or `checks`, which is what Checkers was called until 2026-11. */
export type LinkSearch = Omit<Search, "tab"> & { tab?: Tab | "checks" };

/** The draft an address names; no key at all when it names none. */
export function draftOf(s: Raw): Draft {
  const draft = str(s.draft);
  return draft ? { draft } : {};
}

/** The node an address names; no key at all when it names none. */
export function chosenOf(s: Raw): Chosen {
  const node = str(s.node);
  return node ? { node } : {};
}

export function validateSearch(s: Raw): Search {
  const tab = s.tab === "checks" ? "checkers" : oneOf(s.tab, TABS);
  return {
    harness: str(s.harness),
    from: str(s.from),
    run: str(s.run),
    tab: tab === "harnesses" ? undefined : tab,
    proposal: str(s.proposal),
    show: oneOf(s.show, SHOWS),
    view: oneOf(s.view, VIEWS),
    ...draftOf(s),
    ...chosenOf(s),
    ...layers(s),
  };
}
