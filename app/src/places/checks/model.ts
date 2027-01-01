// Checks as a list (the briefs' Y-07): hundreds of findings as a few things to do. Issues group
// by what fixes them (lib/remedy.ts), and within a group the issues of one check are one row.
// This file is the list's rules in plain functions: which rows a chip shows, which row an address
// opens, the order of the list, and what a row's action is. The words of a row are in lib/check-words.ts.
//
// No React and no @unicron/ui, so `npm test` runs it directly.
import type { Issue } from "../../generated/Issue.ts";
import { byRemedy, REMEDY_ORDER, type CheckGroup, type Context, type Hints, type Remedy } from "../../lib/remedy.ts";
import { SEVERITY_MARK } from "../../shared/severity-marks.ts";
import { count3 } from "../../shell/status.ts";

type WithId = Issue & { id: string };

/** One row of the list: one check with all its issues, in one remedy's group. */
export type Row<T extends WithId = WithId> = {
  /** What the address calls it: the check's name, and `@<remedy>` when two groups hold the check. */
  key: string;
  remedy: Remedy;
  group: CheckGroup<T>;
};

export type Section<T extends WithId = WithId> = { remedy: Remedy; rows: Row<T>[]; issues: number };

/** What the list can show: what is failing and yours, upkeep, what waits on the migration, and what you left for later. */
export type Show = "failing" | "upkeep" | "migration" | "left";

const IN_CHIP: Record<Remedy, Show> = { waiting: "failing", automatic: "failing", agent: "failing", decision: "failing", upkeep: "upkeep", migration: "migration", left: "left" };

/** Every section, in the order the list shows them, each row with its key. */
export function sectionsOf<T extends WithId>(issues: T[], hints: Hints, ctx: Context = {}): Section<T>[] {
  const by = byRemedy(issues, hints, ctx);
  const times = new Map<string, number>();
  for (const s of by) for (const g of s.groups) times.set(g.check, (times.get(g.check) ?? 0) + 1);
  return by.map((s) => ({
    remedy: s.remedy,
    issues: s.count,
    rows: s.groups.map((group) => ({ key: (times.get(group.check) ?? 0) > 1 ? `${group.check}@${s.remedy}` : group.check, remedy: s.remedy, group })),
  }));
}

/** The sections a chip shows. */
export const shownBy = <T extends WithId>(sections: Section<T>[], show: Show): Section<T>[] => sections.filter((s) => IN_CHIP[s.remedy] === show);

/** How many checks each chip holds: its rows. */
export function chipCounts(sections: Section[]): Record<Show, number> {
  const n: Record<Show, number> = { failing: 0, upkeep: 0, migration: 0, left: 0 };
  for (const s of sections) n[IN_CHIP[s.remedy]] += s.rows.length;
  return n;
}

/** The chip a row is under. */
export const chipOf = (row: Row): Show => IN_CHIP[row.remedy];

/** A key as the address may write it: the check, and the remedy when it names one. */
export function parseKey(key: string): { check: string; remedy?: Remedy } {
  const at = key.lastIndexOf("@");
  const remedy = at > 0 ? (key.slice(at + 1) as Remedy) : undefined;
  return remedy && REMEDY_ORDER.includes(remedy) ? { check: key.slice(0, at), remedy } : { check: key };
}

/**
 * The row an address opens. An issue a link names decides (its check's row, wherever it is now);
 * otherwise the check, in the remedy the key names or the first group that holds it. A check that
 * moved to another group since the link was made still lands.
 */
export function findRow<T extends WithId>(sections: Section<T>[], at: { check?: string; issue?: string }): Row<T> | undefined {
  const rows = sections.flatMap((s) => s.rows);
  if (at.issue) {
    const byIssue = rows.find((r) => r.group.issues.some((i) => i.id === at.issue));
    if (byIssue) return byIssue;
  }
  if (!at.check) return undefined;
  const { check, remedy } = parseKey(at.check);
  return rows.find((r) => r.key === at.check) ?? rows.find((r) => r.group.check === check && r.remedy === remedy) ?? rows.find((r) => r.group.check === check);
}

const RANK: Record<Issue["severity"], number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

/**
 * A chip's rows as one plain list (Sean's design decision 2, 2027-01-01): worst first, the ones
 * only you can settle ahead of the rest at the same level, then the one over the most files.
 */
export function listOf<T extends WithId>(sections: Section<T>[], show: Show): Row<T>[] {
  const yours = (r: Row<T>) => (r.remedy === "decision" ? 0 : 1);
  return shownBy(sections, show)
    .flatMap((s) => s.rows)
    .sort((a, b) => RANK[a.group.worst] - RANK[b.group.worst] || yours(a) - yours(b) || b.group.files - a.group.files);
}

/** A row's one action. `choose` only opens it: what there is to choose is in the open check. */
export type RowWord = "Choose" | "Fix" | "Review" | "Bring back";
export type Act = { kind: "choose" | "draft" | "agent" | "review" | "back"; word: RowWord };

export function rowAct(row: Row): Act | null {
  switch (row.remedy) {
    case "waiting":
      return { kind: "review", word: "Review" };
    case "automatic":
      return { kind: "draft", word: "Fix" };
    case "agent":
      return { kind: "agent", word: "Fix" };
    case "decision":
      return { kind: "choose", word: "Choose" };
    case "left":
      return { kind: "back", word: "Bring back" };
    // Upkeep and the migration are nobody's to press.
    default:
      return null;
  }
}

/** Who can fix what, for the head's "Fix 3": how many of the list's rows, and their checks. */
export type Fixers = { total: number; app: string[]; agent: string[] };

export function fixersOf(rows: Row[]): Fixers {
  const of = (remedy: Remedy) => rows.filter((r) => r.remedy === remedy).map((r) => r.group.check);
  const app = of("automatic"), agent = of("agent");
  return { total: app.length + agent.length, app, agent };
}

const LINKS = new Set(["links.resolve", "links.ambiguous", "links.anchor"]);
const PLACED = new Set(["projects.stray", "projects.wrong-layer"]);

/**
 * True when an issue's decision is made in the app (`sy_check::decide`): a link to point somewhere,
 * a file to put in its project, a replaced note to archive. A link in a copy kept as its source has
 * it is only information, and is left alone.
 */
export const canDecide = (i: Issue): boolean =>
  i.count === 1 && i.severity !== "info" &&
  ((LINKS.has(i.check) && i.summary.includes("[[")) || PLACED.has(i.check) || (i.check === "lifecycle.superseded" && i.fix_kind === "retire"));

/** Counts in mono: the shell's one formatter, three digits as Unicron 1.1 draws them. */
export { count3 };

/** What a screen reader hears before a row's title: its severity. The row's name is then "{severity}, {title}", described by its meta. */
export const severityWord = (g: CheckGroup<Issue>): string => SEVERITY_MARK[g.worst].word;

/** What a check's fix kind means, in words. */
const FIX_KIND: Record<string, string> = {
  mechanical: "Mechanical: the app can draft it as a change for you to review",
  edit: "An edit: a person or an agent decides the wording",
  move: "A move: a file or folder belongs somewhere else",
  decide: "A decision: yours to make, with what to weigh",
};
export const fixKind = (kind: string): string => FIX_KIND[kind] ?? kind;

/** The files a check's issues name, each once, in order; and how many more the engine counts than it lists. */
export function filesOf(g: CheckGroup<Issue>): { paths: string[]; more: number } {
  const paths = [...new Set(g.issues.flatMap((i) => i.nodes))];
  return { paths, more: Math.max(0, g.files - paths.length) };
}

/** Whether a path names a file (it ends in an extension), not a folder. */
export const isFile = (path: string | undefined): path is string => !!path && /\.[a-z0-9]+$/i.test(path);

/** A shared value of the issues, or undefined when they differ. */
export function shared<T extends Issue, K extends keyof T>(issues: T[], key: K): T[K] | undefined {
  const first = issues[0]?.[key];
  return issues.every((i) => i[key] === first) ? first : undefined;
}
