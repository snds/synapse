// Skills (Domains & skills today): `/skills` with the skill open, and `/skill` for one skill's
// document beside its contract.
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/skills";
/** One skill's page: its document in focus. */
export const PAGE_PATH = "/skill";

/** The list's chips: every skill, one tier, or the skills a check fails on. */
export const SHOWS = ["foundation", "hub", "spoke", "cross-cutting", "failing"] as const;
export type Show = (typeof SHOWS)[number];

export type Search = { skill?: string; show?: Show } & Layers;
export type PageSearch = { path?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ skill: str(s.skill), show: oneOf(s.show, SHOWS), ...layers(s) });
export const validatePageSearch = (s: Raw): PageSearch => ({ path: str(s.path), ...layers(s) });
