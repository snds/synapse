// The Workspace place (Stage L item L3.10; DESIGN-L §2 place 3): `/workspace`. Its three views are
// Structure (SY-30, the address with no `tab`), Summaries (SY-32) and Projects (SY-33). An item's
// page (SY-31) is the Structure view with `item` set. What's chosen is part of the address, so a
// reload or a link lands on the same view.
import { layers, oneOf, str, text, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/workspace";

/** The views after the first. Structure is the address with no `tab`. */
export const TABS = ["summaries", "projects"] as const;
export type Tab = (typeof TABS)[number];

export type Search = {
  tab?: Tab;
  /** Structure: the kind on show (`skill`, `knowledge`…). None is the first kind with items. */
  kind?: string;
  /** Structure: the knowledge folder on show, under its kind in the tree. */
  folder?: string;
  /** Structure: the source filter (a source's id in `sources.lock`). */
  source?: string;
  /** An item's page (SY-31): its key in its source (a workspace path for the workspace's own). */
  item?: string;
  /** The item's source, when it isn't the one the filter names. */
  from?: string;
  /** Summaries: the folder whose `_summaries.json` is on show. */
  summaries?: string;
  /** Summaries: the entry whose preview is open, by its name in the folder. */
  entry?: string;
  /** Projects: the project open, by its folder. */
  project?: string;
} & Layers;

export function validateSearch(s: Raw): Search {
  return {
    tab: oneOf(s.tab, TABS),
    kind: text(s.kind),
    folder: str(s.folder),
    source: str(s.source),
    item: str(s.item),
    from: str(s.from),
    summaries: str(s.summaries),
    entry: str(s.entry),
    project: str(s.project),
    ...layers(s),
  };
}
