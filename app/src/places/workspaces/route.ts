// Workspaces: the three ways to bring one in. `/import` is the imports (which one, the finding
// open, the review's filter; `new=1` opens the first step, picking a folder), `/merge` imports
// into this workspace (`path` is the folder to read), and `/create` makes a new one.
import { flag, layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const IMPORT_PATH = "/import";
export const MERGE_PATH = "/merge";
export const CREATE_PATH = "/create";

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
