import type { HarnessRow, Harnesses, RunRow, VerdictLine } from "./harnesses.ts";

/** What the gate says when it refuses a harness that isn't the reviewed one, on each criterion. */
const NOT_REVIEWED = "not run: the harness isn't the reviewed one";

/**
 * Why a run is held. The gate says `harness-changed` when the harness isn't the reviewed one; runs
 * gated before it did said `needs-person`, and are known by every criterion carrying the refusal.
 */
export function heldReason(r: Pick<RunRow, "result" | "blocked" | "criteria">): string | null {
  if (r.result !== "blocked") return null;
  const reason = r.blocked?.reason ?? "";
  if (reason === "needs-person" && r.criteria.length > 0 && r.criteria.every((c) => c.note === NOT_REVIEWED)) return "harness-changed";
  return reason;
}

/** One criterion's result in a word, as the lists say it. */
export function resultWords(result: VerdictLine["result"] | string): string {
  const words: Record<string, string> = { pass: "Passed", fail: "Failed", unknown: "Unclear", "not-run": "Not run" };
  return words[result] ?? result;
}

/** Runs as a history: the latest first, whatever order they came in. */
export function newestFirst(runs: RunRow[]): RunRow[] {
  return [...runs].sort((a, b) => Date.parse(b.at) - Date.parse(a.at));
}

/**
 * The gate's notes mark ids and commands with backticks, as Markdown does. On screen they're shown
 * as code, without the marks, so a note reads as a sentence.
 */
export function codeSpans(text: string): { code: boolean; text: string }[] {
  return text.split("`").map((t, i) => ({ code: i % 2 === 1, text: t })).filter((p) => p.text !== "");
}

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

/**
 * A run's person criteria that are still waiting, after any decisions already recorded. None when
 * the run is held because its harness changed: the gate refuses that run whatever you decide, so
 * asking would invite work that counts for nothing (round 3, R4 F2).
 */
export function waitingOnYou(r: RunRow): string[] {
  if (heldReason(r) !== "needs-person") return [];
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
