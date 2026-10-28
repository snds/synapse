import type { HarnessRow, Harnesses, RunRow } from "./harnesses.ts";

/**
 * What on the Harnesses screen waits for you, first (Sean's review, 2026-10-28: the screen read as
 * an agent's view; the person's next step belongs at the top, and the header summarises rather than
 * reporting the checks' own self-test).
 */
export type NeedsYou = {
  /** Runs held for a criterion only you can decide, with the criteria still undecided. */
  decisions: { run: RunRow; criteria: string[] }[];
  /** Workspace tools whose checks go to you until you trust them. */
  untrusted: string[];
  /** Harness changes waiting for your review. */
  proposals: number;
  /** Built-in checks that fail their own self-test: a problem in the app, rare, shown only when true. */
  brokenChecks: number;
};

/** A run's person criteria that are still waiting, after any decisions already recorded. */
export function waitingOnYou(r: RunRow): string[] {
  if (r.result !== "blocked" || r.blocked?.reason !== "needs-person") return [];
  return r.criteria
    // A person criterion, or a measured one no trusted check can decide here (it goes to you)
    .filter((c) => c.result === "not-run" && (c.class === "person" || (c.class === "measured" && !c.counted)))
    .filter((c) => c.level !== "should" && !r.decisions[c.id])
    .map((c) => c.id);
}

export function needsYou(d: Harnesses): NeedsYou {
  return {
    decisions: d.runs.map((run) => ({ run, criteria: waitingOnYou(run) })).filter((x) => x.criteria.length > 0),
    untrusted: d.tools.filter((t) => !t.trusted).map((t) => t.tool),
    proposals: d.proposals.length,
    brokenChecks: d.checks.filter((c) => !c.ok).length,
  };
}

/** True when nothing on the screen waits for you. */
export function nothingWaits(n: NeedsYou): boolean {
  return n.decisions.length === 0 && n.untrusted.length === 0 && n.proposals === 0 && n.brokenChecks === 0;
}

/**
 * What a harness's supply means for you, in a sentence: below 100% is less guidance for agents, not
 * a failure, so it says so and names what's missing instead of reading as a warning to act on.
 */
export function supplyNote(h: HarnessRow): { pct: number; missing: string[]; text: string } {
  const pct = Math.round(h.coverage.supply_resolution * 100);
  const missing = h.criteria.filter((c) => c.gaps.length > 0).map((c) => c.id);
  if (pct >= 100) return { pct, missing, text: "Everything this harness asks agents to load is in this workspace. Nothing to do." };
  const which = missing.length ? ` Missing for ${missing.join(", ")}.` : "";
  return {
    pct,
    missing,
    text: `Agents following this harness get less guidance here: ${pct}% of what it asks them to load exists in this workspace.${which} It blocks nothing; runs are gated the same.`,
  };
}
