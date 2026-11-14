// Search: `/search` with the words (`q`) and, when the results are narrowed, one kind.
import { layers, oneOf, text, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/search";

/** What a result can be, in the order the chips show them. */
export const KINDS = ["knowledge", "skills", "checks", "harnesses", "projects", "settings"] as const;
export type Kind = (typeof KINDS)[number];

export type Search = { q?: string; kind?: Kind } & Layers;

export function validateSearch(s: Raw): Search {
  // An empty search is the address with no `q`.
  const q = text(s.q);
  return { q: q === "" ? undefined : q, kind: oneOf(s.kind, KINDS), ...layers(s) };
}
