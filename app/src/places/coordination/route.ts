// Coordination: `/coordination` (Stage L item L5.19, D247; SY-60 to SY-64). Live sessions by machine
// (SY-60) by default; `?view=claims` is claims and leases (SY-61, `kind` filters it); `?view=collision`
// is one paused write (SY-62, `session` and `path`); `?view=handoff` hands a session off or shows
// its handoff (SY-63, `session`); `?view=family` is the family tree (SY-64, `project`, `session`).
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";
import { KINDS, type KindFilter } from "./words.ts";

export const PATH = "/coordination";

export const VIEWS = ["claims", "collision", "handoff", "family"] as const;

/** No view named: live sessions (SY-60). */
export type View = (typeof VIEWS)[number];

export type Search = {
  view?: View;
  /** The session a collision, handoff or family view is about. */
  session?: string;
  /** The paused file, for a collision. */
  path?: string;
  /** The project, for the family tree. */
  project?: string;
  /** The claims' filter. */
  kind?: KindFilter;
} & Layers;

export const validateSearch = (s: Raw): Search => ({
  view: oneOf(s.view, VIEWS),
  session: str(s.session),
  path: str(s.path),
  project: str(s.project),
  kind: oneOf(s.kind, KINDS),
  ...layers(s),
});
