/**
 * What an agent run will likely cost, and the limits it runs under (Sean's app feedback,
 * 2026-10-28). The estimate doesn't depend on which agent runs it: tokens are counted the same
 * way for every agent, and dollars are a range over what agents commonly charge per token, so the
 * dialog never names one vendor's price.
 */
import { tokens } from "./imports.ts";

/** Where the cost limits are kept: a preference, with a scope like any other (D149). */
export const COST_LIMITS_KEY = "agents.cost_limits";

/** The least and most a run may spend: each file stops at `per_file`, the run at `per_run`. */
export type CostLimits = { per_file: number; per_run: number };

/** The limits before you set any: what the fix dialog's fields started at, with a total. */
export const DEFAULT_LIMITS: CostLimits = { per_file: 1, per_run: 20 };

/**
 * Dollars per million tokens, low and high: a blend of reading and writing across the agents a
 * workspace commonly runs. A wide range on purpose; the real cost shows after the run.
 */
export const RATE_PER_MILLION = { low: 3, high: 15 };

/** The likely cost of `n` tokens, low and high, in dollars. */
export function likelyDollars(n: number): { low: number; high: number } {
  return { low: (n / 1_000_000) * RATE_PER_MILLION.low, high: (n / 1_000_000) * RATE_PER_MILLION.high };
}

/** Dollars as people read them: cents under $10, whole dollars above, and "under $0.01". */
export function usd(n: number): string {
  if (n > 0 && n < 0.01) return "under $0.01";
  return n < 10 ? `$${n.toFixed(2)}` : `$${Math.round(n).toLocaleString()}`;
}

/** A run's likely cost in words: `about 120k tokens`, `$0.36 to $1.80`. */
export function likelyCost(n: number): { tokens: string; dollars: string } {
  const { low, high } = likelyDollars(n);
  return { tokens: `about ${tokens(n)}`, dollars: low === high ? usd(low) : `${usd(low)} to ${usd(high)}` };
}

/** Limits as read back from a preference, with any part missing or wrong set to its default. */
export function limitsOf(v: unknown): CostLimits {
  const o = (v && typeof v === "object" ? v : {}) as Partial<Record<keyof CostLimits, unknown>>;
  const num = (x: unknown, d: number) => (typeof x === "number" && Number.isFinite(x) && x > 0 ? x : d);
  const per_file = num(o.per_file, DEFAULT_LIMITS.per_file);
  // The run's limit is never under one file's.
  return { per_file, per_run: Math.max(per_file, num(o.per_run, DEFAULT_LIMITS.per_run)) };
}

/** True when the likely cost may reach the run's limit, so some files may not be fixed. */
export const mayStop = (n: number, limits: CostLimits) => likelyDollars(n).high > limits.per_run;
