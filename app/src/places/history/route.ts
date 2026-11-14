// History: `/history` with the override open. `kind` narrows the list to one kind of record.
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/history";

/** The kinds the list can be narrowed to: your gate overrides, runs (agent fixes and tools), and check runs. */
export const KINDS = ["overrides", "runs", "checks"] as const;
export type Kind = (typeof KINDS)[number];

export type Search = { override?: string; kind?: Kind } & Layers;

export const validateSearch = (s: Raw): Search => ({ override: str(s.override), kind: oneOf(s.kind, KINDS), ...layers(s) });
