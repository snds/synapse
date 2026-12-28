// Checks as a list (the briefs' Y-07): hundreds of findings as a few things to do. Issues group
// by what fixes them (lib/remedy.ts), and within a group the issues of one check are one row.
// This file is the list's rules in plain functions: which rows a chip shows, which row an address
// opens, what a group's and a row's action is, and the words of a row.
//
// No React and no @unicron/ui, so `npm test` runs it directly.
import type { Issue } from "../../generated/Issue.ts";
import { byRemedy, isBulk, REMEDY_ORDER, type CheckGroup, type Context, type Hints, type Remedy } from "../../lib/remedy.ts";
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

/** The chips: what is failing and yours, upkeep, and what waits on the migration. */
export type Show = "failing" | "upkeep" | "migration";

const IN_CHIP: Record<Remedy, Show> = { waiting: "failing", automatic: "failing", agent: "failing", decision: "failing", upkeep: "upkeep", migration: "migration" };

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
  const n: Record<Show, number> = { failing: 0, upkeep: 0, migration: 0 };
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

/** What a group's header offers. */
export type HeaderAction =
  | { kind: "review" }
  /** The app drafts them at once: free, no cost check, one change to review. */
  | { kind: "draft"; n: number; checks: string[] }
  /** An agent: "Fix {n}" across two or more checks (made and committed), "Draft {n}" for one (reviewed). Either opens the cost check. */
  | { kind: "agent"; verb: "Fix" | "Draft"; n: number; checks: string[] };

export function headerAction(section: Section): HeaderAction | null {
  const checks = section.rows.map((r) => r.group.check);
  if (section.remedy === "waiting") return { kind: "review" };
  if (section.remedy === "automatic") return { kind: "draft", n: section.issues, checks };
  if (section.remedy === "agent") return { kind: "agent", verb: isBulk({ checks }) ? "Fix" : "Draft", n: section.issues, checks };
  // A decision is yours, one at a time; the migration and upkeep are nobody's to press.
  return null;
}

/** What a row offers for its check alone. One check is never a bulk fix, so an agent drafts it. */
export function rowAction(row: Row): HeaderAction | null {
  const checks = [row.group.check];
  const n = row.group.issues.length;
  if (row.remedy === "waiting") return { kind: "review" };
  if (row.remedy === "automatic") return { kind: "draft", n, checks };
  if (row.remedy === "agent") return { kind: "agent", verb: isBulk({ checks }) ? "Fix" : "Draft", n, checks };
  return null;
}

/** An action's words: "Review", "Draft 003", "Fix 012". Counts in three digits, as mono writes them. */
export const actionWords = (a: HeaderAction): string => (a.kind === "review" ? "Review" : `${a.kind === "draft" ? "Draft" : a.verb} ${count3(a.n)}`);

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

/** The word on the phone's primary button for a check's detail. */
export function phoneWord(remedy: Remedy): string | null {
  if (remedy === "waiting") return "Review";
  if (remedy === "automatic") return "Draft";
  if (remedy === "agent") return "Fix";
  if (remedy === "decision") return "Copy prompt";
  return null;
}

/** Counts in mono: the shell's one formatter, three digits as Unicron 1.1 draws them. */
export { count3 };

/** A row's meta line: `03 ISSUES OVER 52 FILES // skills.description-length`. The check's name stays as written. */
export function metaLine(g: CheckGroup<Issue>): string {
  // Where it is, as the approved redesign writes a row: the first file, then how many more.
  const { paths, more } = filesOf(g);
  if (paths.length === 0) return g.check;
  const rest = paths.length - 1 + more;
  return rest > 0 ? `${paths[0]} and ${rest.toLocaleString("en-US")} more` : paths[0];
}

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
