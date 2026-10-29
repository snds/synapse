// What a run will likely cost, and its limits (app feedback 2026-10-28). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULT_LIMITS, likelyCost, limitsOf, mayStop, usd } from "./cost.ts";

test("the likely cost names tokens and a dollar range, not one agent's price", () => {
  assert.deepEqual(likelyCost(120_000), { tokens: "about 120k tokens", dollars: "$0.36 to $1.80" });
  assert.deepEqual(likelyCost(2_000_000), { tokens: "about 2m tokens", dollars: "$6.00 to $30" });
});

test("dollars read as people read them", () => {
  assert.equal(usd(0.004), "under $0.01");
  assert.equal(usd(0), "$0.00");
  assert.equal(usd(1234.4), "$1,234");
});

test("limits fall back to their defaults, and a run's is never under a file's", () => {
  assert.deepEqual(limitsOf(undefined), DEFAULT_LIMITS);
  assert.deepEqual(limitsOf({ per_file: "x", per_run: -1 }), DEFAULT_LIMITS);
  assert.deepEqual(limitsOf({ per_file: 5, per_run: 2 }), { per_file: 5, per_run: 5 });
});

test("a run that may pass its limit says so", () => {
  assert.equal(mayStop(1_000_000, { per_file: 1, per_run: 10 }), true);
  assert.equal(mayStop(100_000, { per_file: 1, per_run: 10 }), false);
});
