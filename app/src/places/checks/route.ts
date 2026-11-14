// Checks (Health today): `/health`. The address keeps its name so old links work (plan 17,
// section 7). What's selected is part of it: an issue, a severity, a view, a fix, a tool run.
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/health";

export const SEVERITIES = ["critical", "high", "medium", "low", "info"] as const;
export type Severity = (typeof SEVERITIES)[number];

/** The views a link may name. `checks` is the first view; `issues` was its name until 2026-11. */
export const TABS = ["checks", "issues", "fixes", "tools", "scores"] as const;
export type Tab = (typeof TABS)[number];

/**
 * What the place reads. The first view (Checks) is the address with no `tab`, so `checks`,
 * `issues` and nothing all read the same. `scores` still shows where it does today, until the
 * scorecards move to Imports.
 */
export type Search = {
  issue?: string;
  severity?: Severity;
  tab?: "fixes" | "tools" | "scores";
  fix?: string;
  run?: string;
  /** Opens one remedy's issues in place, as Home does (f-open-in-place). */
  remedy?: "decision";
  /** An issue picked from the decisions sheet goes back to it (f-issue-back). */
  from?: "decision";
} & Layers;

/** What a link to the place may say: the same, and a view by any of its names. */
export type LinkSearch = Omit<Search, "tab"> & { tab?: Tab };

export function validateSearch(s: Raw): Search {
  const tab = oneOf(s.tab, TABS);
  return {
    issue: str(s.issue),
    severity: oneOf(s.severity, SEVERITIES),
    tab: tab === "fixes" || tab === "tools" || tab === "scores" ? tab : undefined,
    fix: str(s.fix),
    run: str(s.run),
    remedy: oneOf(s.remedy, ["decision"] as const),
    from: oneOf(s.from, ["decision"] as const),
    ...layers(s),
  };
}
