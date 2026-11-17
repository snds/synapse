// Sample data for the last-run view (Stage L L4.4, SY-42): the service's `harness_last_run` for
// `research.finding`, laid out as `sy_service::last_run` lays it. Two runs: the last one passed
// with the judged gate (c5) skipped, and an older one Synapse's write pause stopped at the work
// step. The other harnesses have no runs in this sample.
import type { LastRun } from "../generated/LastRun.ts";
import type { LastRunNodeState } from "../generated/LastRunNodeState.ts";
import type { LastRunStep } from "../generated/LastRunStep.ts";
import type { LastRunView } from "../generated/LastRunView.ts";
import { sampleHarnessGraphs } from "./harness-graphs.ts";

const HARNESS = "research.finding";
/** 2026-11-16 at 16:40 UTC. */
const T = Date.parse("2026-11-16T16:40:00Z") / 1000;
const TOOLS: Record<string, string> = { c1: "research.citations-resolve", c2: "research.dates", c3: "research.confidence-stated", c4: "research.quote-length" };

function title(id: string): string {
  return sampleHarnessGraphs[HARNESS].nodes.find((n) => n.id === id)?.title ?? id;
}

function at(seq: number, s: number, hook: string, tool: string, outcome: string, rest: Partial<LastRunStep> & Pick<LastRunStep, "nodes" | "words">): LastRunStep {
  return { seq, at: s, time: new Date(s * 1000).toISOString().replace(".000", ""), hook, tool, outcome, gate: null, path: null, ms: null, ...rest };
}

function edit(seq: number, s: number, tool: string, path: string, ms: number, outcome = "allow"): LastRunStep {
  const paused = outcome === "block";
  return at(seq, s, "PreToolUse", tool, outcome, {
    gate: paused ? "sy.pause" : null,
    path,
    ms,
    nodes: [{ node: "step:work", state: paused ? "blocked" : "ran" }],
    words: paused ? `Synapse paused ${tool} ${path}` : `${tool} ${path}`,
  });
}

function gate(seq: number, s: number, c: string): LastRunStep {
  return at(seq, s, "Stop", TOOLS[c], "allow", {
    gate: c,
    nodes: [
      { node: "step:self-check", state: "ran" },
      { node: `tool:${TOOLS[c]}`, state: "ran" },
      { node: `gate:${c}`, state: "ran" },
    ],
    words: title(`gate:${c}`),
  });
}

function laid(r: Omit<LastRun, "states" | "from" | "to">): LastRun {
  const states: Record<string, LastRunNodeState> = {};
  for (const s of r.steps) for (const t of s.nodes) states[t.node] = t.state;
  for (const id of r.skipped) states[id] = "skipped";
  return { ...r, states, from: r.steps[0].at, to: r.steps[r.steps.length - 1].at };
}

const B = T + 3600;
const passed = laid({
  run: "run-5d1c8e20a7f3b914",
  session: "cc-2f9e0c41",
  result: "passed",
  steps: [
    edit(41, B, "Write", "notes/finding.md", 4),
    edit(44, B + 38, "Edit", "notes/finding.md", 3),
    gate(47, B + 92, "c1"),
    gate(48, B + 93, "c2"),
    gate(49, B + 93, "c3"),
    gate(50, B + 94, "c4"),
    at(51, B + 97, "Stop", "agent", "allow", { nodes: [], words: "The agent stopped" }),
  ],
  skipped: ["gate:c5"],
  stopped_at: null,
});

const paused = laid({
  run: "run-0b7a3c9de4f21865",
  session: "cc-7a41d903",
  result: "blocked",
  steps: [edit(12, T, "Write", "notes/draft.md", 5), edit(15, T + 61, "Edit", "notes/finding.md", 7, "block")],
  skipped: [],
  stopped_at: "step:work",
});

const RUNS = [passed, paused];

/** The sample service's `harness_last_run`: the harness's runs, and the one asked for or the last. */
export function sampleHarnessLastRun(id: unknown, run: unknown): LastRunView {
  if (typeof id !== "string" || !sampleHarnessGraphs[id]) throw new Error(`harness_last_run: no harness named ${String(id)} in this sample`);
  const runs = id === HARNESS ? RUNS : [];
  const chosen = typeof run === "string" ? runs.find((r) => r.run === run) : runs[0];
  return structuredClone({
    harness: id,
    runs: runs.map((r) => ({ run: r.run, session: r.session, from: r.from, to: r.to, result: r.result, events: r.steps.length })),
    run: chosen ?? null,
  });
}
