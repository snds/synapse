// Workspaces: the three ways to bring one in. `/import` is the imports (which one, the finding
// open, the review's filter; `new=1` opens the first step, picking a folder), `/merge` imports
// into this workspace (`path` is the folder to read), and `/create` makes a new one.
import { flag, layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const IMPORT_PATH = "/import";
export const MERGE_PATH = "/merge";
export const CREATE_PATH = "/create";
/** Import through the holding area (L6.9, SY-100 to SY-104): which import, its step, what's open. */
export const HOLDING_PATH = "/import/holding";

/** The review's filters that an address carries; "all" is the address with none. */
export const FILTERS = ["waiting", "accept", "edit", "reject"] as const;
export type Filter = (typeof FILTERS)[number];

export type ImportSearch = { id?: string; finding?: string; filter?: Filter; new?: true } & Layers;
export type MergeSearch = { path?: string } & Layers;
export type CreateSearch = Layers;

export const validateImportSearch = (s: Raw): ImportSearch => ({
  id: str(s.id),
  finding: str(s.finding),
  filter: oneOf(s.filter, FILTERS),
  new: flag(s.new),
  ...layers(s),
});
export const validateMergeSearch = (s: Raw): MergeSearch => ({ path: str(s.path), ...layers(s) });
export const validateCreateSearch = (s: Raw): CreateSearch => ({ ...layers(s) });

/** The holding area's steps (SY-100 to SY-104) and its verdict filters. */
export const HOLDING_STEPS = ["pick", "scan", "sort", "promote", "map"] as const;
export const VERDICTS = ["live", "dead", "unsure"] as const;
export type HoldingSearch = {
  id?: string;
  step?: (typeof HOLDING_STEPS)[number];
  item?: string;
  batch?: number;
  filter?: (typeof VERDICTS)[number];
} & Layers;
export const validateHoldingSearch = (s: Raw): HoldingSearch => ({
  id: str(s.id),
  step: oneOf(s.step, HOLDING_STEPS),
  item: str(s.item),
  batch: typeof s.batch === "number" ? s.batch : Number.isInteger(Number(str(s.batch))) && str(s.batch) ? Number(s.batch) : undefined,
  filter: oneOf(s.filter, VERDICTS),
  ...layers(s),
});
