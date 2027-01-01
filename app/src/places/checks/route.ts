// Checks (Health today): `/health`. The address keeps its name so old links work (plan 17,
// section 7). What's selected is part of it: an issue, a severity, a view, a fix, a tool run.
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/health";

export const SEVERITIES = ["critical", "high", "medium", "low", "info"] as const;
export type Severity = (typeof SEVERITIES)[number];

/** The views a link may name. `checks` is the first view; `issues` was its name until 2026-11. */
export const TABS = ["checks", "issues", "fixes", "tools", "scores", "findings", "digest", "corrections", "proposals", "cleanup"] as const;
export type Tab = (typeof TABS)[number];

/**
 * What the place reads. The first view (Checks) is the address with no `tab`, so `checks`,
 * `issues` and nothing all read the same. `scores` is read so its old links land: the scorecards
 * live on Imports now, and the view sends the address there.
 */
/** What the Checks view lists: what is failing and yours (no parameter), upkeep, what waits on the migration, or what you left for later. */
export const SHOWS = ["upkeep", "migration", "left"] as const;
export type Show = (typeof SHOWS)[number];

export type Search = {
  /** The check whose row is open: its name, and `@<remedy>` when two groups hold the same check. */
  check?: string;
  /** An issue a link names: its check's row is open, and the issue is ringed (D107). */
  issue?: string;
  /** What the filter shows: `upkeep`, `migration` or `left`. None is Failing. */
  show?: Show;
  severity?: Severity;
  tab?: "fixes" | "tools" | "scores" | "findings" | "digest" | "corrections" | "proposals" | "cleanup";
  fix?: string;
  /** Proposals (L7.3): a "make this a skill" offer not drafted yet, by its key. */
  offer?: string;
  /** Digest (L7.2): an earlier digest, by the day its week began (`2026-11-02`). None is the latest. */
  digest?: string;
  /** The clean-up scan (L6.10): the group whose items are open, by its key. */
  group?: string;
  /** Course corrections (L3.7): the correction whose record is open, by its notice's id. */
  correction?: string;
  run?: string;
  /** Opens the first problem that needs your decision. */
  remedy?: "decision";
  /** Was the way back to the decisions sheet (f-issue-back). Read and ignored: the breadcrumb is the way back now. */
  from?: "decision";
} & Layers;

/** What a link to the place may say: the same, and a view by any of its names. */
export type LinkSearch = Omit<Search, "tab"> & { tab?: Tab };

export function validateSearch(s: Raw): Search {
  const tab = oneOf(s.tab, TABS);
  return {
    check: str(s.check),
    issue: str(s.issue),
    show: oneOf(s.show, SHOWS),
    severity: oneOf(s.severity, SEVERITIES),
    tab: tab === "fixes" || tab === "tools" || tab === "scores" || tab === "findings" || tab === "digest" || tab === "corrections" || tab === "proposals" || tab === "cleanup" ? tab : undefined,
    fix: str(s.fix),
    offer: str(s.offer),
    digest: str(s.digest),
    correction: str(s.correction),
    group: str(s.group),
    run: str(s.run),
    remedy: oneOf(s.remedy, ["decision"] as const),
    from: oneOf(s.from, ["decision"] as const),
    ...layers(s),
  };
}
