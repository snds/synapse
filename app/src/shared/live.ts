// What is running now (cross-app decisions 1, the first channel; the briefs' Y-04 and Y-08): the
// status line's live item on desktop, the status strip on a phone. Four things can run: an agent
// fixing files (`FIXING // 12 OF 55`), an import's scan (`SCANNING // PASS 02 OF 05`), a workspace
// tool (`RUNNING // {label}`), and a read of the workspace (`CHECKING // {workspace}`).
// No React and no engine call, so `npm test` runs it directly; `useLive` (hooks.ts) feeds it.

/** A run of agent fixes (the service's `agent_fix_jobs`). */
export type FixJob = { id: string; state: string; files: number; results: unknown[]; in_progress?: string[] };
/** An import (the service's `imports`). */
export type Scan = { id: string; name: string; state: string; passes: { state: string }[] };
/** A run of a workspace tool (the service's `tool_jobs`). */
export type ToolRun = { id: string; tool: string; run: string; state: string };

export type LiveInput = {
  fixes?: FixJob[];
  imports?: Scan[];
  tools?: ToolRun[];
  /** Set while the workspace is being read, with its name when that is known. */
  reading?: { workspace?: string } | null;
};

export type Live =
  /**
   * An agent fixing files: `done` of `of` have ended. Once asked to stop it finishes the files in
   * hand (`left` of them) and starts no more (D192), so it can't be stopped again.
   */
  | { kind: "fix"; id: string; done: number; of: number; stopping: boolean; left: number }
  /** An import's scan: the pass it is on, counted from 1. */
  | { kind: "scan"; id: string; name: string; pass: number; of: number }
  | { kind: "tool"; id: string; tool: string; run: string }
  | { kind: "read"; workspace?: string };

/**
 * Everything running, the one to show first: a run you started and can stop comes before a scan,
 * a scan before a tool, and the workspace's own read last. Within a kind, in the service's order
 * (newest first).
 */
export function live(input: LiveInput): Live[] {
  const out: Live[] = [];
  for (const j of input.fixes ?? []) {
    if (j.state !== "running" && j.state !== "stopping") continue;
    out.push({ kind: "fix", id: j.id, done: j.results.length, of: j.files, stopping: j.state === "stopping", left: j.in_progress?.length ?? 0 });
  }
  for (const i of input.imports ?? []) {
    if (i.state !== "scanning") continue;
    const ended = i.passes.filter((p) => p.state !== "waiting" && p.state !== "running").length;
    out.push({ kind: "scan", id: i.id, name: i.name, pass: Math.min(ended + 1, Math.max(i.passes.length, 1)), of: i.passes.length });
  }
  for (const t of input.tools ?? []) {
    if (t.state === "running") out.push({ kind: "tool", id: t.id, tool: t.tool, run: t.run });
  }
  if (input.reading) out.push({ kind: "read", workspace: input.reading.workspace });
  return out;
}

/** A run's share done, from 0 to 1, for the segmented bar; null for what has no count (a tool, a read). */
export function share(l: Live): number | null {
  if (l.kind === "fix") return l.of > 0 ? Math.min(l.done / l.of, 1) : null;
  if (l.kind === "scan") return l.of > 0 ? Math.min((l.pass - 1) / l.of, 1) : null;
  return null;
}
