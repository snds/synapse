// What happened in this workspace, as one list (the briefs' Y-22): your gate overrides, runs of
// agent fixes, runs of workspace tools, and runs of the checks, merged by time, newest first.
// History shows all of it; Overview shows today's. The four lists come from calls that exist
// (`overrides`, `agent_fix_jobs`, `tool_jobs`, `history`); nothing new is asked of the service.
// No React and no engine call, so `npm test` runs it directly; `useActivity` (hooks.ts) feeds it.

/** The least each record needs here; a row carries the whole record it was given. */
type AnOverride = { id: string; at: string };
type AFixRun = { id: string; started: string };
type AToolRun = { id: string; started: string };
type ACheckRun = { at: string };

export type ActivityInput<O extends AnOverride, F extends AFixRun, T extends AToolRun, C extends ACheckRun> = {
  overrides?: O[];
  fixes?: F[];
  tools?: T[];
  checks?: C[];
};

/** One row: its kind, an id unique in the list, when it happened (ms), and the record itself. */
export type Activity<O extends AnOverride = AnOverride, F extends AFixRun = AFixRun, T extends AToolRun = AToolRun, C extends ACheckRun = ACheckRun> =
  | { kind: "override"; id: string; at: number; override: O }
  | { kind: "fix"; id: string; at: number; job: F }
  | { kind: "tool"; id: string; at: number; job: T }
  | { kind: "check"; id: string; at: number; run: C };

/** What History's chips narrow the list to. Runs are agent fixes and tools together. */
export type ActivityFilter = "overrides" | "runs" | "checks";

const FILTER: Record<Activity["kind"], ActivityFilter> = { override: "overrides", fix: "runs", tool: "runs", check: "checks" };
/** At the same moment: what you did first, then what ran. */
const ORDER: Record<Activity["kind"], number> = { override: 0, fix: 1, tool: 2, check: 3 };

/** The lists as one, newest first. A record whose time can't be read is left out rather than misplaced. */
export function activity<O extends AnOverride, F extends AFixRun, T extends AToolRun, C extends ACheckRun>(
  input: ActivityInput<O, F, T, C>,
  filter?: ActivityFilter,
): Activity<O, F, T, C>[] {
  const rows: Activity<O, F, T, C>[] = [
    ...(input.overrides ?? []).map((override): Activity<O, F, T, C> => ({ kind: "override", id: `override:${override.id}`, at: Date.parse(override.at), override })),
    ...(input.fixes ?? []).map((job): Activity<O, F, T, C> => ({ kind: "fix", id: `fix:${job.id}`, at: Date.parse(job.started), job })),
    ...(input.tools ?? []).map((job): Activity<O, F, T, C> => ({ kind: "tool", id: `tool:${job.id}`, at: Date.parse(job.started), job })),
    ...(input.checks ?? []).map((run): Activity<O, F, T, C> => ({ kind: "check", id: `check:${run.at}`, at: Date.parse(run.at), run })),
  ];
  return rows
    .filter((r) => Number.isFinite(r.at) && (!filter || FILTER[r.kind] === filter))
    .sort((a, b) => b.at - a.at || ORDER[a.kind] - ORDER[b.kind]);
}

/** How many rows each chip holds, and all of them. */
export function activityCounts(rows: { kind: Activity["kind"] }[]): Record<ActivityFilter | "all", number> {
  const out = { all: rows.length, overrides: 0, runs: 0, checks: 0 };
  for (const r of rows) out[FILTER[r.kind]] += 1;
  return out;
}

/** The rows from `from` (ms) on: Overview's "today" is the list since local midnight. */
export const since = <R extends { at: number }>(rows: R[], from: number): R[] => rows.filter((r) => r.at >= from);

/** Local midnight before `now`, in ms. */
export function startOfDay(now: number): number {
  const d = new Date(now);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** The rows under a heading per local day, newest day first; `day` is that day's midnight (ms). */
export function byDay<R extends { at: number }>(rows: R[]): { day: number; rows: R[] }[] {
  const days: { day: number; rows: R[] }[] = [];
  for (const r of rows) {
    const day = startOfDay(r.at);
    const last = days[days.length - 1];
    if (last && last.day === day) last.rows.push(r);
    else days.push({ day, rows: [r] });
  }
  return days;
}
