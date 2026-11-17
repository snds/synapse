// The harness diagram's last-run view (Stage L L4.4, SY-42): the service's `harness_last_run`
// (one run's hook events, already laid onto the design view's nodes by `sy_service::last_run`)
// turned into what the canvas draws at each replay step. Pure, so the tests read it without a
// window.
//
// The service decides where each event lands; nothing here guesses. A replay at step k draws the
// states the first k events left; the skipped branches show only once the replay reaches the end,
// since "skipped" is known only when the harness gate has run.
import type { LastRun } from "../generated/LastRun.ts";
import type { LastRunChoice } from "../generated/LastRunChoice.ts";
import type { LastRunNodeState } from "../generated/LastRunNodeState.ts";
import type { LastRunResult } from "../generated/LastRunResult.ts";
import type { LastRunStep } from "../generated/LastRunStep.ts";
import type { LastRunView } from "../generated/LastRunView.ts";
import type { Diagram, DiagramEdge, DiagramNode, NodeState } from "./harness-diagram.ts";

export type { LastRun, LastRunChoice, LastRunNodeState, LastRunResult, LastRunStep, LastRunView };

/** One replay position: the states drawn, and the nodes the step just reached. */
export type Frame = {
  states: Record<string, LastRunNodeState>;
  /** The nodes the step at this position lands on: the pulse runs into them. */
  current: string[];
};

/** The states after the first `step` events (0 is before any; `steps.length` is the end). */
export function frame(run: LastRun, step: number): Frame {
  const n = Math.max(0, Math.min(step, run.steps.length));
  const states: Record<string, LastRunNodeState> = {};
  for (const s of run.steps.slice(0, n)) for (const t of s.nodes) states[t.node] = t.state;
  if (n === run.steps.length) for (const id of run.skipped) states[id] = "skipped";
  const current = n > 0 ? run.steps[n - 1].nodes.map((t) => t.node) : [];
  return { states, current };
}

/**
 * A box's state on the canvas. A collapsed group stands for its members: blocked when any is,
 * ran when any ran, skipped when every one with a state was skipped.
 */
export function boxState(d: DiagramNode, states: Record<string, LastRunNodeState>): NodeState {
  if (d.kind !== "group" || !d.group) return states[d.id] ?? "idle";
  const seen = d.group.members.map((m) => states[m]).filter((s): s is LastRunNodeState => !!s);
  if (seen.includes("blocked")) return "blocked";
  if (seen.includes("ran")) return "ran";
  return seen.length > 0 ? "skipped" : "idle";
}

/** Every box's state, by its id on the canvas. */
export function boxStates(dg: Diagram, states: Record<string, LastRunNodeState>): Record<string, NodeState> {
  return Object.fromEntries(dg.nodes.map((d) => [d.id, boxState(d, states)]));
}

/** The boxes a set of node ids is drawn in: the node, or the closed group holding it. */
export function boxesOf(dg: Diagram, ids: string[]): Set<string> {
  const out = new Set<string>();
  for (const d of dg.nodes) {
    if (ids.includes(d.id) || (d.kind === "group" && d.group?.members.some((m) => ids.includes(m)))) out.add(d.id);
  }
  return out;
}

/** An edge the run went along: from a box that ran, into one that ran or stopped it. */
export function edgeRan(e: DiagramEdge, boxes: Record<string, NodeState>): boolean {
  const to = boxes[e.to];
  return boxes[e.from] === "ran" && (to === "ran" || to === "blocked");
}

/** The edges the pulse runs along: into the boxes the current step reached, from ones that ran. */
export function pulseEdges(dg: Diagram, boxes: Record<string, NodeState>, current: Set<string>): DiagramEdge[] {
  return dg.edges.filter((e) => current.has(e.to) && boxes[e.from] === "ran");
}

/** `16:41:52`, in the viewer's own time. */
export function clock(at: number): string {
  return new Date(at * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
}

/** `16:41`. */
export function shortClock(at: number): string {
  return clock(at).slice(0, 5);
}

/** The Result column: what the step decided, in a word, with the time for a step that just ran. */
export function resultWord(s: LastRunStep): string {
  if (s.outcome === "block") return "Blocked";
  if (s.outcome === "ask") return "Waiting";
  if (s.outcome === "warn") return "Warned";
  if (s.gate && s.nodes.some((t) => t.node.startsWith("gate:"))) return "Passed";
  return `Ran ${shortClock(s.at)}`;
}

const RESULT_WORD: Record<LastRunResult, string> = { passed: "Passed", blocked: "Blocked", unfinished: "Not gated yet" };

/** The run's state, in a word, for its head line and the picker. */
export function runResultWord(r: LastRunResult): string {
  return RESULT_WORD[r];
}

/** The run panel's sentence: how it ended, and what it skipped. */
export function summary(run: LastRun, titleOf: (id: string) => string | undefined): string {
  const skipped = run.skipped.filter((id) => !id.startsWith("tool:")).length;
  const branches = skipped === 0 ? "" : skipped === 1 ? " One branch was skipped." : ` ${skipped} branches were skipped.`;
  if (run.result === "blocked") {
    const at = run.stopped_at ? titleOf(run.stopped_at) : undefined;
    return at ? `Stopped at “${at}”.` : "A gate stopped it.";
  }
  if (run.result === "passed") return `Every gate passed.${branches}`;
  return "The harness gate hasn't run yet.";
}

/** Runs are numbered oldest first: the newest of 14 kept is run 14. */
export function runNumber(view: LastRunView, run: string): number {
  const i = view.runs.findIndex((r) => r.run === run);
  return i < 0 ? 0 : view.runs.length - i;
}

/** The replay's place in words: `STEP 9 OF 10 // 16:41:52`, or where it stopped. */
export function stepWords(run: LastRun, step: number): string {
  const n = run.steps.length;
  if (n === 0) return "NO EVENTS YET";
  // At the end of a blocked run, the place is the step that stopped it.
  let stop = -1;
  run.steps.forEach((s, i) => {
    if (s.nodes.some((t) => t.state === "blocked")) stop = i;
  });
  const stopped = step >= n && run.result === "blocked" && stop >= 0;
  const k = stopped ? stop + 1 : Math.max(1, Math.min(step, n));
  return `${stopped ? "STOPPED AT " : ""}STEP ${k} OF ${n} // ${clock(run.steps[k - 1].at)}`;
}
