// The numbers beside the places (the briefs' Y-01): each sidebar item's count, the marks the
// collapsed rail shows on an icon, the agent apps found here, and whether an update waits.
// Every number is real, read from what the app already loaded; a list not read yet gives no
// number. No React and no engine call, so `npm test` runs it directly; `useNavCounts` (hooks.ts)
// feeds it.
import { askedByAgent } from "./agent-asks.ts";
import { waitingOnYou, type Run } from "./needs-you.ts";

type Severity = "critical" | "high" | "medium" | "low" | "info";

export type NavInput = {
  /** The workspace as last read. Absent while it is first read, and after a failed read. */
  overview?: { issues: { id?: string; check: string; severity: Severity }[]; coverage: { files: number }; upkeep?: Record<string, string>; left?: Record<string, string> };
  skills?: unknown[];
  harnesses?: { harnesses: unknown[]; runs: Run[]; tools: { trusted: boolean }[]; proposals: unknown[] };
  projects?: { path: string }[];
  agents?: { id: string; label: string; detected: boolean }[];
  imports?: { state: string }[];
  /** A new build is ready (`updateBadge`). */
  update?: boolean;
  /** The saved proposals (fixes and harness changes), in the service's order. Only those still proposed wait. */
  proposals?: { id: string; state?: string; why?: string; asked?: object }[];
  /** The setup changes agents asked for. Only those still waiting wait. */
  setup?: { state: string }[];
  /**
   * The Checks place's own "Failing" count (places/checks/model.ts, `chipCounts`), so the item and
   * the page say one number in one unit: checks that fail and are yours, not their issues.
   */
  failing?: number;
  /** The failing checks only you can settle: the ones Needs you lists. */
  choices?: number;
};

export type Counted = "skills" | "knowledge" | "harnesses" | "checks" | "projects" | "imports";
export type Marked = "checks" | "harnesses" | "projects";

export type NavCounts = {
  /** The count each item shows. A place with no entry shows none (Overview and History never do). */
  counts: Partial<Record<Counted, number>>;
  /**
   * The marks on the collapsed rail's icons, present only above zero. Checks: critical and high
   * issues that are yours (neutral). Harnesses: changes to review, checkers waiting for your
   * trust, and held runs with no project here. Projects: runs held for your decision in a project. The last two are in the needs-you tone.
   */
  marks: Partial<Record<Marked, number>>;
  /** The agent apps found on this device, in the catalog's order: one sidebar item each. */
  agents: { id: string; label: string }[];
  /** The Settings item's mark. */
  update: boolean;
  /**
   * What waits on you, by the place that lists it (Synapse 4, cross-app §2 as amended 2026-11-16):
   * things that can wait show here as a count in the needs-you tone, on every place, and their
   * block shows on the Overview only. Checks: choices to make, and fixes the app drafted to review (what an agent asked for waits
   * under the Overview's Agents ask). Harnesses: changes to review,
   * checkers waiting for your trust, and runs held for you with no project here. Projects: runs held for your decision in a project. Settings:
   * setup changes an agent asked for. Present only above zero, and in the open sidebar too.
   */
  waiting: Partial<Record<Waited, number>>;
};

export type Waited = "checks" | "harnesses" | "projects" | "settings";

/** Upkeep is the app's own (D193), and what you left for later isn't asked for now: only the other issues are yours. */
const yours = (o: NonNullable<NavInput["overview"]>) => o.issues.filter((i) => !(i.check in (o.upkeep ?? {})) && !(i.id !== undefined && i.id in (o.left ?? {})));

export function navCounts(input: NavInput): NavCounts {
  const out: NavCounts = { counts: {}, marks: {}, agents: (input.agents ?? []).filter((a) => a.detected).map(({ id, label }) => ({ id, label })), update: input.update === true, waiting: {} };
  // Setup changes wait whatever the workspace holds: they are the app's own upkeep.
  const setup = (input.setup ?? []).filter((r) => r.state === "waiting").length;
  if (setup > 0) out.waiting.settings = setup;
  const o = input.overview;
  // No counts while the workspace is first read, after a failed read, or in an empty workspace.
  if (!o || o.coverage.files === 0) return out;

  const mine = yours(o);
  // Checks, not issues: the page head and its Failing chip count the same (Y-01 row 5, Y-07).
  out.counts.checks = input.failing ?? new Set(mine.map((i) => i.check)).size;
  out.counts.knowledge = o.coverage.files;
  if (input.skills) out.counts.skills = input.skills.length;
  if (input.projects) out.counts.projects = input.projects.length;
  if (input.imports) out.counts.imports = input.imports.filter((i) => i.state !== "written").length;

  const urgent = mine.filter((i) => i.severity === "critical" || i.severity === "high").length;
  if (urgent > 0) out.marks.checks = urgent;

  if (input.choices) out.waiting.checks = input.choices;

  const h = input.harnesses;
  if (h) {
    out.counts.harnesses = h.harnesses.length;
    // Held runs count where their Decide goes: a run in a project that is here, on Projects; a run
    // with no project, or one that isn't here, on Harnesses (the block opens it at /harnesses?run=).
    // Until the projects are read, only the runs with no project are counted.
    const known = input.projects ? new Set(input.projects.map((p) => p.path)) : null;
    const held = h.runs.filter((r) => waitingOnYou(r).length > 0);
    const inProject = held.filter((r) => !!r.project && !!known?.has(r.project)).length;
    const homeless = held.filter((r) => !r.project || (known !== null && !known.has(r.project))).length;
    const waiting = h.proposals.length + h.tools.filter((t) => !t.trusted).length + homeless;
    if (waiting > 0) out.marks.harnesses = out.waiting.harnesses = waiting;
    // Fixes: the proposals that aren't harness changes, still proposed.
    const harnessIds = new Set((h.proposals as { id?: string }[]).map((p) => p?.id).filter(Boolean));
    const fixes = (input.proposals ?? []).filter((p) => (p.state === undefined || p.state === "proposed") && !harnessIds.has(p.id) && !askedByAgent({ why: p.why ?? "", asked: p.asked })).length;
    if (fixes > 0) out.waiting.checks = (out.waiting.checks ?? 0) + fixes;
    if (inProject > 0) out.marks.projects = out.waiting.projects = inProject;
  }
  return out;
}
