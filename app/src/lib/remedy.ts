/**
 * What can be done about each issue (Sean's UI review round 2, F20–F22). Health and Home don't
 * list problems for you to work out; they group them by remedy, each with its action:
 *
 * - **automatic:** a mechanical fix the engine drafts by itself (`draft_fixes`).
 * - **agent:** an edit an agent can draft on your OK, checked before and after (`agent_fix`).
 * - **decision:** a move, or an edit no agent is asked to make: yours to decide, with the fix named.
 * - **migration:** a model v1 rule the migration fixes everywhere at once (D88).
 *
 * A file already in a waiting proposal is **waiting** instead: there's a draft to review.
 */
import type { Issue } from "@/generated/Issue";

export type Remedy = "waiting" | "automatic" | "agent" | "decision" | "migration";

export const REMEDY_ORDER: Remedy[] = ["waiting", "automatic", "agent", "decision", "migration"];

/** Each remedy in words: a heading, and what happens when you act on it. */
export const REMEDY: Record<Remedy, { title: string; does: string; icon: "rule" | "build_circle" | "smart_toy" | "person" | "hourglass_top" }> = {
  waiting: { title: "Drafted, waiting for your review", does: "A fix for these is drafted. Review the change, then accept or reject it.", icon: "rule" },
  automatic: { title: "Fixes the app makes", does: "Mechanical fixes. The app drafts them as one change for you to review.", icon: "build_circle" },
  agent: { title: "Fixes an agent can draft", does: "Edits an agent writes on your OK. The checks run before and after, and you review the result.", icon: "smart_toy" },
  decision: { title: "Needs your decision", does: "Moves and edits only you can decide. Each names its fix.", icon: "person" },
  migration: { title: "Waits on the migration", does: "Rules the model migration fixes everywhere at once (D88). Nothing to do one by one.", icon: "hourglass_top" },
};

/** The overview's remedy hints: older services send none. */
export type Hints = { automatic?: string[]; not_for_agents?: Record<string, string> };

/** What the files and issues around a remedy are: the files a proposal waits on, and the issues an
 * agent estimate left out (by `blindKey`), each with why. */
export type Context = { waiting?: Set<string>; blind?: Map<string, string> };

/** An issue left out of an agent run, as the estimate names it: its file and its check. */
export const blindKey = (path: string, check: string) => `${path}\n${check}`;

/** Why no agent is asked to draft an issue's fix, when none is. */
export function whyNotAgent(i: Issue, hints: Hints, ctx: Context = {}): string | undefined {
  const notFor = hints.not_for_agents?.[i.check];
  if (notFor) return notFor;
  return i.nodes.map((n) => ctx.blind?.get(blindKey(n, i.check))).find(Boolean);
}

/** An issue's remedy. */
export function remedyOf(i: Issue, hints: Hints, ctx: Context = {}): Remedy {
  if (i.summary.startsWith("Migration pending")) return "migration";
  if (i.nodes.length > 0 && i.nodes.every((n) => ctx.waiting?.has(n))) return "waiting";
  if (i.fix_kind === "mechanical" && (hints.automatic ?? []).includes(i.check)) return "automatic";
  const blind = i.nodes.length > 0 && i.nodes.every((n) => ctx.blind?.has(blindKey(n, i.check)));
  if (i.fix_kind === "edit" && !(i.check in (hints.not_for_agents ?? {})) && !blind) return "agent";
  return "decision";
}

/** Issues that share a check, as one group: the check, its issues, and the files they cover. */
export type CheckGroup<T extends Issue> = { check: string; issues: T[]; files: number; worst: Issue["severity"] };

const RANK: Record<Issue["severity"], number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

/** Issues by remedy, in REMEDY_ORDER, each remedy's issues grouped by check, worst first. */
export function byRemedy<T extends Issue>(issues: T[], hints: Hints, ctx: Context = {}): { remedy: Remedy; groups: CheckGroup<T>[]; count: number }[] {
  const out = new Map<Remedy, Map<string, T[]>>();
  for (const i of issues) {
    const r = remedyOf(i, hints, ctx);
    const checks = out.get(r) ?? new Map<string, T[]>();
    checks.set(i.check, [...(checks.get(i.check) ?? []), i]);
    out.set(r, checks);
  }
  return REMEDY_ORDER.filter((r) => out.has(r)).map((remedy) => {
    const groups = [...out.get(remedy)!.entries()].map(([check, list]) => ({
      check,
      issues: list,
      files: list.reduce((n, i) => n + i.count, 0),
      worst: list.reduce<Issue["severity"]>((w, i) => (RANK[i.severity] < RANK[w] ? i.severity : w), "info"),
    }));
    groups.sort((a, b) => RANK[a.worst] - RANK[b.worst] || b.files - a.files);
    return { remedy, groups, count: groups.reduce((n, g) => n + g.issues.length, 0) };
  });
}

/** Words for the checks the real workspace raises most, so a group reads as what's wrong. */
const CHECK_TITLE: Record<string, string> = {
  "skills.description-length": "Skill descriptions over the length limit",
  "skills.spec": "Skills that don't follow the Agent Skills spec",
  "structure.schema": "Frontmatter that doesn't match its schema",
  "batons.size": "Batons over their size limit",
  "batons.index": "Baton history without an index",
  "links.resolve": "Links that lead nowhere",
  "tools.manifest-honesty": "A tool's manifest that says more than it does",
  "facts.drift": "Facts that drifted from their home",
  "facts.view-current": "Views that are out of date",
  "frontmatter.portable": "Frontmatter values YAML readers read differently",
  "walls.persona-content": "Employer specifics in personal files",
  "coverage.should-move": "Projects that belong in the Projects folder",
  "identity.present": "Nodes without a permanent ID",
};

/** A group's heading: the check in words, or its one issue's summary. */
export function groupTitle(g: CheckGroup<Issue>): string {
  return CHECK_TITLE[g.check] ?? (g.issues.length === 1 ? g.issues[0].summary : g.check);
}

/** A count with its noun: `1 file`, `52 files`. */
export const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;
