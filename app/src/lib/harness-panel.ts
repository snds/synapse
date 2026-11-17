// The harness diagram's side column (Stage L items L4.7 and L4.5; Figma "Synapse — Stage L
// designs", page 05 Harnesses): the node side panel of SY-41 and the blocked gate of SY-43. Pure,
// so the tests read it without a window.
//
// - **The node panel (L4.7).** What the chosen node is, as its kind needs: a read's file and hash,
//   a gate's criterion and the check that decides it, a tool's name and whether the workspace
//   supplies it, a step's job. Then its edges, in words. "Ask about this" scopes the chat to the
//   node's file, or to the harness's own file when the node has none.
// - **A held node (L4.5).** On the last-run view, a node the run stopped at: a gate the harness
//   gate failed or left to a person, or the work step Synapse's write pause stopped. A gate's
//   detail comes from the run's own record (the `harnesses` read: each criterion's result and the
//   check's note), never guessed. A failed check gets two ways out: Fix (the chat drafts the fix
//   for the person to send) and Override, a person's decision recorded through the gate's own
//   decision flow (`harness_decide`), with their reason. A criterion only a person decides gets
//   "It meets this" and "It doesn't" instead. The write pause isn't a gate of the harness and no
//   one overrides it here: it lifts when the file is free.
import type { HarnessEdge } from "../generated/HarnessEdge.ts";
import type { HarnessGraph } from "../generated/HarnessGraph.ts";
import type { HarnessNode } from "../generated/HarnessNode.ts";
import type { LastRun } from "../generated/LastRun.ts";
import type { LastRunStep } from "../generated/LastRunStep.ts";
import { isItemPath, type ChatScope } from "./chat.ts";
import type { HarnessRow, RunRow, VerdictLine } from "./harnesses.ts";

/** One line of the panel: a Field Row's label and value. */
export type Fact = { label: string; value: string };

const KIND_WORD: Record<HarnessNode["kind"], string> = { read: "Read", step: "Step", gate: "Gate", tool: "Tool" };

/** A read's place in the load chain, or the kind of file it is, in words. */
const ROLE_WORD: Record<string, string> = {
  foundation: "A foundation the hub builds on",
  hub: "The hub that loads first",
  spoke: "A spoke the hub loads",
  skill: "A skill",
  knowledge: "Knowledge",
  framework: "A framework",
  reference: "A reference",
  missing: "Something this workspace doesn't have yet",
  "per-task": "Given with each task",
  "per-project": "Given by each project",
};

/** Who decides a gate, by its class. */
const CLASS_WORD: Record<string, string> = {
  measured: "A check decides it",
  judged: "A judge decides it",
  person: "A person decides it",
  unbound: "Nothing decides it yet",
};

/** Whether the workspace supplies what a node stands for. */
const SUPPLY_WORD: Record<HarnessNode["supply"], string> = {
  ready: "Supplied",
  missing: "Missing",
  "per-task": "Given with each task",
  "per-project": "Given by each project",
};

/** The panel's overline: the kind, and its state (`GATE // SELECTED`, `GATE // BLOCKED`). */
export function panelOverline(n: HarnessNode, state?: string): string {
  return `${KIND_WORD[n.kind]} // ${(state ?? "selected").toUpperCase()}`;
}

/** A hash as the panel shows it: its first 12 characters. */
export const shortHash = (h: string): string => h.slice(0, 12);

/** The check id in a gate's detail line (`c4: values.on-token` → `values.on-token`). */
export function checkOf(n: HarnessNode): string {
  const at = n.detail.indexOf(": ");
  return at < 0 ? n.detail : n.detail.slice(at + 2);
}

/** Where a node comes from, in words. */
export function fromWords(n: HarnessNode): string | null {
  if (!n.from) return null;
  if (n.from === "workspace") return "This workspace";
  if (n.from === "built in") return "Built into Synapse";
  return `Source ${n.from}`;
}

/**
 * What the panel says about a node, by kind: a read's file and hash, a gate's criterion and its
 * check, a tool's name and supply, a step's job. `hash` is the read's file hash, once read.
 */
export function nodeFacts(n: HarnessNode, opts: { hash?: string | null } = {}): Fact[] {
  const out: Fact[] = [];
  const from = fromWords(n);
  if (n.kind === "read") {
    out.push({ label: "What it is", value: `${ROLE_WORD[n.role] ?? n.role}${n.loaded ? ", read before the work" : ""}.` });
    if (n.path) out.push({ label: "File", value: n.path });
    else out.push({ label: "Needs", value: n.detail });
    if (n.path && opts.hash) out.push({ label: "Hash", value: shortHash(opts.hash) });
  } else if (n.kind === "gate") {
    const id = n.id.replace(/^gate:/, "");
    const level = n.level === "must-not" ? "must not" : (n.level ?? "must");
    out.push({ label: "Criterion", value: `${id} // ${level}` });
    out.push({ label: "Check", value: checkOf(n) });
    out.push({ label: "Decided by", value: `${CLASS_WORD[n.role] ?? n.role}${n.counts === false ? ", shown, not counted" : ""}.` });
  } else if (n.kind === "tool") {
    out.push({ label: "Tool", value: n.title });
    out.push({ label: "Supply", value: SUPPLY_WORD[n.supply] });
    out.push({ label: "What it checks", value: n.detail });
    if (n.path) out.push({ label: "File", value: n.path });
  } else {
    out.push({ label: "What it does", value: n.detail });
  }
  if (n.criteria.length > 0 && n.kind !== "gate") out.push({ label: n.criteria.length === 1 ? "Serves criterion" : "Serves criteria", value: n.criteria.join(", ") });
  if (from) out.push({ label: "Source", value: from });
  return out;
}

/** One edge as the panel lists it: which way, its kind in words, and the node at its other end. */
export type EdgeLine = { id: string; way: "in" | "out"; kind: HarnessEdge["kind"]; words: string; other: string };

const EDGE_IN: Record<HarnessEdge["kind"], string> = { context: "Context from", check: "Checked after", tool: "Called by" };
const EDGE_OUT: Record<HarnessEdge["kind"], string> = { context: "Context to", check: "Check", tool: "Calls" };

/** The node's edges, incoming first, each in words: "Context from Self-check". */
export function edgeLines(g: HarnessGraph, id: string): EdgeLine[] {
  const title = (x: string) => g.nodes.find((n) => n.id === x)?.title ?? x;
  const ins = g.edges.filter((e) => e.to === id).map((e): EdgeLine => ({ id: e.id, way: "in", kind: e.kind, words: `${EDGE_IN[e.kind]} ${title(e.from)}`, other: e.from }));
  const outs = g.edges.filter((e) => e.from === id).map((e): EdgeLine => ({ id: e.id, way: "out", kind: e.kind, words: `${EDGE_OUT[e.kind]} ${title(e.to)}`, other: e.to }));
  return [...ins, ...outs];
}

const isPath = (s: string | null | undefined): s is string => !!s && isItemPath(s);

/**
 * The chat's scope for "Ask about this": the node's own file, or the harness's file when the node
 * has none (a gate, a step, a missing read). None when neither is a workspace file.
 */
export function nodeChatScope(n: HarnessNode, harness: { id: string; file?: string | null }, prompt?: string): ChatScope | null {
  const item = isPath(n.path) ? n.path : isPath(harness.file) ? harness.file : null;
  if (!item) return null;
  const kind = KIND_WORD[n.kind].toLowerCase();
  return { item, label: `this ${kind}`, title: `${n.title} (${kind})`, kind, key: `harness:${harness.id}:${n.id}`, ...(prompt ? { prompt } : {}) };
}

/** How a held node's detail reads, and which ways out it has. */
export type Hold = {
  /** `gate`: a gate of this harness; `pause`: Synapse's write pause on the work step. */
  kind: "gate" | "pause";
  node: string;
  /** The criterion's id, for a gate. */
  criterion: string | null;
  /** The Needs You block's one sentence, or the pause's. */
  why: string;
  /** What the check found, one line each: the evidence. */
  found: string[];
  /** The event that stopped it, when the run's events hold one. */
  step: LastRunStep | null;
  /** The ways out. `override`: Fix and Override. `person`: It meets this, It doesn't. `none`. */
  ways: "override" | "person" | "none";
  /** Why the ways out can't be used now, when they can't. */
  shut: string | null;
  /** A decision already recorded for this criterion on this run. */
  decided: { result: string; by: string; at: string; note?: string } | null;
};

/** The event that stopped a node: the last blocking event that lands on it. */
export function stoppingStep(run: LastRun, node: string): LastRunStep | null {
  let found: LastRunStep | null = null;
  for (const s of run.steps) if (s.nodes.some((t) => t.node === node && t.state === "blocked")) found = s;
  return found;
}

/**
 * The file the run's work was written to: its last edit's path. Fix scopes the chat to it, since
 * that is what the fix changes; a Stop event carries no path.
 */
export function workFile(run: LastRun): string | null {
  for (let i = run.steps.length - 1; i >= 0; i--) {
    const s = run.steps[i];
    if (s.hook === "PreToolUse" && s.path && isItemPath(s.path)) return s.path;
  }
  return null;
}

/** A check's note split into the lines it found (the checks join their problems with "; "). */
export function foundLines(note: string | undefined): string[] {
  if (!note) return [];
  return note
    .split("; ")
    .map((s) => s.trim())
    .filter(Boolean);
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/**
 * A held node's detail: why it stopped, the evidence, and the ways out. `record` is the run's own
 * record (the `harnesses` read), when it has one; without it the gate shows no evidence and takes
 * no decision, since a decision needs the run's record.
 */
export function holdOf(run: LastRun, n: HarnessNode, record?: RunRow | null): Hold | null {
  if (run.states[n.id] !== "blocked") return null;
  const step = stoppingStep(run, n.id);
  if (n.kind === "step") {
    const what = step?.path ? `${step.tool} ${step.path}` : "a write";
    return { kind: "pause", node: n.id, criterion: null, why: `Synapse paused ${what}. It goes on once the file is free.`, found: [], step, ways: "none", shut: null, decided: null };
  }
  if (n.kind !== "gate") return null;
  const criterion = n.id.replace(/^gate:/, "");
  const line: VerdictLine | undefined = record?.criteria.find((c) => c.id === criterion);
  const decided = record?.decisions[criterion] ?? null;
  const found = foundLines(line?.note);
  const person = line?.class === "person" || step?.outcome === "ask" || n.role === "person";
  let why: string;
  if (person) why = "Only you can decide this. The run waits until you do.";
  else if (line?.result === "fail") why = found.length > 0 ? `The check found ${plural(found.length, "problem", "problems")}.` : "The check failed.";
  else if (line?.result === "not-run" && line.note) why = `The check didn't run: ${line.note}.`;
  else why = "The gate stopped the run here.";
  let shut: string | null = null;
  if (!record) shut = "This run's record isn't in this workspace, so no decision can be recorded on it.";
  else if (record.blocked?.reason === "harness-changed") shut = "The harness changed since review. No decision counts until a review approves the change.";
  else if (!line) shut = `The run's last check has no criterion ${criterion}.`;
  return { kind: "gate", node: n.id, criterion, why, found: person ? [] : found, step, ways: person ? "person" : "override", shut, decided };
}

/** The line under the evidence: the check that decided and when (`From sy check … at 18:02:41.`). */
export function holdSource(h: Hold, clock: (at: number) => string): string {
  if (!h.step) return h.ways === "override" ? "Overrides need a reason." : "";
  const from = h.step.hook === "Stop" ? `From ${h.step.tool} at ${clock(h.step.at)}.` : `From ${h.step.hook} at ${clock(h.step.at)}.`;
  return h.ways === "override" ? `${from} Overrides need a reason.` : from;
}

/** A recorded decision in words: "Overridden by you at 18:04: the claims are quoted from the brief." */
export function decidedWords(d: NonNullable<Hold["decided"]>, when: string): string {
  const what = d.result === "pass" ? "Passed" : "Failed";
  const who = d.by === "owner" ? "you" : d.by;
  return `${what} by ${who} at ${when}${d.note ? `: ${d.note}` : ""}. It counts the next time the run is gated.`;
}

/** What Fix puts in the chat for the person to send: the gate, what it found, and the ask. */
export function fixPrompt(n: HarnessNode, h: Hold, harness: HarnessRow | { id: string }): string {
  const found = h.found.length > 0 ? ` What the check found: ${h.found.join("; ")}.` : "";
  return `The ${harness.id} gate "${n.title}" (${h.criterion}) blocked the work.${found} Fix the work so this gate passes, as a proposal I can review.`;
}

/** The person's reason for an override, ready to record, or why it isn't. */
export function overrideReason(text: string): { ok: true; note: string } | { ok: false; why: string } {
  const note = text.trim().replace(/\s+/g, " ");
  if (note.length < 8) return { ok: false, why: "Say why in a few words." };
  if (note.length > 500) return { ok: false, why: "Keep the reason under 500 characters." };
  return { ok: true, note };
}
