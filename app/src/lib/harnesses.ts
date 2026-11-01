import { queryOptions } from "@tanstack/react-query";
import { api } from "@/lib/engine";
import { heldReason } from "@/lib/harness-summary";

/** One criterion as the Harnesses screen shows it (the service's `harnesses` method). */
export type HarnessCriterion = {
  id: string;
  level: "must" | "must-not" | "should";
  statement: string;
  class: "measured" | "judged" | "person" | "unbound";
  /** The check id, "a judge", "the owner", or why it's unbound. */
  check: string;
  /** Whether the engine can decide it today. */
  built: boolean;
  counts: boolean;
  /** What this workspace can't supply for it. */
  gaps: string[];
};

export type HarnessCoverage = {
  resolved: number;
  gaps: number;
  task_bound: number;
  project_bound: number;
  supply_resolution: number;
  unsupplied: string[];
};

export type HarnessRow = {
  id: string;
  title: string;
  version: number;
  domain: string;
  /** "the library", or the workspace's own file. */
  source: string;
  /** The gate accepts it: the library's own, or a version an applied proposal recorded. */
  reviewed: boolean;
  coverage: HarnessCoverage;
  criteria: HarnessCriterion[];
};

export type VerdictLine = { id: string; level: string; class: string; result: "pass" | "fail" | "unknown" | "not-run"; counted: boolean; note?: string };

export type RunRow = {
  run: string;
  harness: string;
  task: string;
  attempts: number;
  result: "pass" | "fail" | "blocked";
  blocked?: { reason: string; note?: string } | null;
  at: string;
  mode: "explore" | "ship";
  criteria: VerdictLine[];
  proposals: string[];
  decisions: Record<string, { result: string; by: string; at: string }>;
  /** The project the run is for, as its baton's path; null for a run outside any project, or one gated before runs knew. */
  project?: string | null;
  /** The work-list item it was for, when its session named one. */
  item?: string | null;
};

export type SurfaceReach = { surface: string; label: string; mechanism: "stop-hook" | "mcp" | "rules" | "none"; can_block: boolean; note: string };

export type CheckRow = { id: string; rule: string; reads: string[]; planted: number; ok: boolean; problems: string[] };

/**
 * A workspace tool that decides checks: trusted by you, by its merge (the intent gate), or waiting,
 * and why. `files` are what its hash covers, so approving it means approving exactly these.
 */
export type WorkspaceCheck = {
  tool: string; implements: string[]; hash: string; trusted: boolean; trusted_by: "you" | "merge" | null; why: string;
  manifest: string; entry: string; files: string[];
};

/** One calibration round's counts (plan 15, D160): never the owner's notes. */
export type CalibrationRound = { tool: string; date: string; raised: number; partly: number; missed: number; weakest: string | null; leaks: number; line: string };

/** A tool that calibration rounds can measure, with its rounds, oldest first. */
export type CalibrationRow = { tool: string; rounds: CalibrationRound[] };

/** A tool manifest that couldn't be read, with why. Its tool isn't run or trusted until it can be. */
export type UnreadableTool = { path: string; why: string };

export type HarnessProposal = { id: string; title: string; state: string; created: string };

export type Harnesses = {
  harnesses: HarnessRow[];
  runs: RunRow[];
  surfaces: SurfaceReach[];
  checks: CheckRow[];
  tools: WorkspaceCheck[];
  calibration?: CalibrationRow[];
  unreadable?: UnreadableTool[];
  proposals: HarnessProposal[];
};

export const harnessesQuery = queryOptions({ queryKey: ["harnesses"], queryFn: () => api<Harnesses>("harnesses"), staleTime: 30_000 });

/** Supply resolution as a share, with what it's out of. */
export function supply(c: HarnessCoverage): { pct: number; of: number } {
  const of = c.resolved + c.gaps;
  return { pct: Math.round(c.supply_resolution * 100), of };
}

/** A verdict in a few words. */
export function verdictWords(r: Pick<RunRow, "result" | "blocked" | "criteria">): string {
  if (r.result !== "blocked") return r.result === "pass" ? "Passed" : "Failed";
  const why: Record<string, string> = {
    "needs-person": "Needs a person",
    "harness-changed": "Harness changed",
    "retry-cap": "Out of retries",
    "missing-input": "Evidence missing",
    "proposal-pending": "Waiting on a proposal",
    "missing-access": "Needs access",
  };
  return why[heldReason(r) ?? ""] ?? "Blocked";
}
