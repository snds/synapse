// What waits on you, and which of it shows first (the briefs' Y-04; cross-app decisions 1 and 2).
// One needs-you shape shows at a time: the desktop block, or the phone's strip. This file picks
// what it holds from what the app has already read. No React and no engine call, so `npm test`
// runs it directly; `useNeedsYou` (hooks.ts) feeds it.
//
// The priority: an agent's call counting down, then a write that is paused until you choose who
// carries on (it goes with Coordination, D298), then proposals to review (fixes and harness
// changes), then setup changes an agent asked for (D147), then harness runs held for your
// decision. Issues that need your decision are failing checks, not requests, so they are not here.

import type { CoordPause } from "../generated/CoordPause.ts";
import { byHarness } from "./review/model.ts";

/** One criterion of a run's verdict, as the gate wrote it. */
export type Verdict = { id: string; level: string; class: string; result: string; counted: boolean; note?: string };

/** The parts of a run that say whether it's held, and for what. */
export type HeldRun = {
  result: string;
  blocked?: { reason: string; note?: string } | null;
  criteria: Verdict[];
  decisions: Record<string, unknown>;
};

/** What the gate says when it refuses a harness that isn't the reviewed one, on each criterion. */
const NOT_REVIEWED = "not run: the harness isn't the reviewed one";

/**
 * Why a run is held. The gate says `harness-changed` when the harness isn't the reviewed one; runs
 * gated before it did said `needs-person`, and are known by every criterion carrying the refusal.
 */
export function heldReason(r: Pick<HeldRun, "result" | "blocked" | "criteria">): string | null {
  if (r.result !== "blocked") return null;
  const reason = r.blocked?.reason ?? "";
  if (reason === "needs-person" && r.criteria.length > 0 && r.criteria.every((c) => c.note === NOT_REVIEWED)) return "harness-changed";
  return reason;
}

/**
 * A run's person criteria that are still waiting, after any decisions already recorded. None when
 * the run is held because its harness changed: the gate refuses that run whatever you decide, so
 * asking would invite work that counts for nothing (round 3, R4 F2).
 */
export function waitingOnYou(r: HeldRun): string[] {
  if (heldReason(r) !== "needs-person") return [];
  return r.criteria
    // A person criterion, or a measured one no trusted check can decide here (it goes to you)
    .filter((c) => c.result === "not-run" && (c.class === "person" || (c.class === "measured" && !c.counted)))
    .filter((c) => c.level !== "should" && !r.decisions[c.id])
    .map((c) => c.id);
}

/** An agent's call waiting for an answer, with the moment it's refused on this page's clock. */
export type Call = { n: number; service: string; identity: string; tool: string; deadline: number };
/** A proposal: a fix, or a change to a harness. */
export type Change = { id: string; title: string; state?: string; files?: string[] };
/** A setup change an agent asked for. */
export type Request = { id: string; installer: string; state: string; created: number };
/** A harness run, as far as waiting goes. */
export type Run = HeldRun & { run: string; task: string; at: string; project?: string | null };

/** Everything the app has read that may wait. A list not read yet is left out. */
export type Waiting = {
  calls?: Call[];
  /** Writes paused because another agent holds the file (Coordination). */
  pauses?: CoordPause[];
  /** The saved proposals, in the service's order. Only those still proposed wait. */
  proposals?: Change[];
  /** The harness changes among them, as Harnesses lists them. The rest of `proposals` are fixes. */
  harnessChanges?: Change[];
  setup?: Request[];
  runs?: Run[];
};

/**
 * What the place on screen already lists, so the block never shows a thing twice: Fixes on its
 * Waiting chip, Harnesses' Proposed section, Upkeep's details, one run's own detail, and the Ask
 * first layer while it is open.
 */
export type Own = { calls?: boolean; pauses?: boolean; fixes?: boolean; harnessChanges?: boolean; setup?: boolean; runs?: boolean; run?: string };

export type Need =
  /** The call that runs out first. */
  | { kind: "call"; count: number; call: Call }
  /** The first paused write, as the service orders them. */
  | { kind: "pause"; count: number; pause: CoordPause }
  /**
   * Proposals to review. `first` is the one Review opens, `titles` the first two, and `all` where
   * "See all" goes: Checks' fixes, or Harnesses when every one is a harness change. `harnesses` is how many harnesses they change.
   */
  | { kind: "proposals"; count: number; fixes: number; harnessChanges: number; harnesses: number; first: Change & { harness: boolean }; titles: string[]; all: "fixes" | "harnesses" }
  | { kind: "setup"; count: number; first: Request }
  /** Runs to decide, newest first. `criteria` are the first run's that still wait. */
  | { kind: "runs"; count: number; run: Run; criteria: string[] };

/** What runs out while you wait: an agent's call, and a paused write. */
export type TimedNeed = Extract<Need, { kind: "call" | "pause" }>;

export type NeedsYou = {
  /** What the block or the strip shows, or null when nothing waits (or the place lists all of it). */
  first: Need | null;
  /** The other kinds that wait, in priority order: Overview lists them under "Waiting on you". */
  rest: Need[];
  /** How many things of other kinds wait: the title's `// +{n}`. */
  more: number;
};

/** The first thing that waits, by Y-04's priority, and what waits behind it. */
export function needsYou(w: Waiting, own: Own = {}): NeedsYou {
  const needs: Need[] = [];

  const calls = own.calls ? [] : [...(w.calls ?? [])].sort((a, b) => a.deadline - b.deadline);
  if (calls.length) needs.push({ kind: "call", count: calls.length, call: calls[0] });

  const pauses = own.pauses ? [] : w.pauses ?? [];
  if (pauses.length) needs.push({ kind: "pause", count: pauses.length, pause: pauses[0] });

  const proposed = (c: Change) => c.state === undefined || c.state === "proposed";
  const harnessIds = new Set((w.harnessChanges ?? []).map((c) => c.id));
  const fixes = own.fixes ? [] : (w.proposals ?? []).filter((c) => proposed(c) && !harnessIds.has(c.id));
  const changes = own.harnessChanges ? [] : (w.harnessChanges ?? []).filter(proposed);
  const both = [...fixes.map((c) => ({ ...c, harness: false })), ...changes.map((c) => ({ ...c, harness: true }))];
  if (both.length) {
    needs.push({
      kind: "proposals", count: both.length, fixes: fixes.length, harnessChanges: changes.length, harnesses: byHarness(changes).length,
      first: both[0], titles: both.slice(0, 2).map((c) => c.title), all: fixes.length === 0 ? "harnesses" : "fixes",
    });
  }

  const setup = own.setup ? [] : (w.setup ?? []).filter((r) => r.state === "waiting").sort((a, b) => b.created - a.created);
  if (setup.length) needs.push({ kind: "setup", count: setup.length, first: setup[0] });

  const runs = (own.runs ? [] : w.runs ?? [])
    .filter((r) => r.run !== own.run)
    .map((run) => ({ run, criteria: waitingOnYou(run) }))
    .filter((x) => x.criteria.length > 0)
    .sort((a, b) => Date.parse(b.run.at) - Date.parse(a.run.at));
  if (runs.length) needs.push({ kind: "runs", count: runs.length, run: runs[0].run, criteria: runs[0].criteria });

  const [first = null, ...rest] = needs;
  return { first, rest, more: rest.reduce((n, x) => n + x.count, 0) };
}

/**
 * What waits when every change is a harness change, said by harness, as the notifications say it
 * (crates/sy-service/src/glance.rs, `harness_row`): changes to one harness are a choice.
 */
export function harnessWords(n: { harnessChanges: number; harnesses: number }): string {
  if (n.harnesses > 1) return `${n.harnesses} harnesses have changes to review`;
  return n.harnessChanges > 1 ? `1 harness has ${n.harnessChanges} changes to choose from` : "1 harness has a change to review";
}

/** How many things wait in all, whatever their kind. */
export const waitingCount = (n: NeedsYou): number => (n.first?.count ?? 0) + n.more;

/**
 * Whether the desktop block shows (Synapse 4; cross-app decisions §2 as amended 2026-11-16): on
 * every place for an agent's call, which runs out in two minutes; on the Overview only for what
 * can wait (proposals, setup changes, runs to decide), which every place shows instead as a count
 * in the needs-you tone beside the place that lists it (nav-counts.ts, `waiting`).
 */
export const blockShows = (first: Need | null, home: boolean): boolean => !!first && (first.kind === "call" || home);
