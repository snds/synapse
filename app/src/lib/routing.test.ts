import { test } from "node:test";
import assert from "node:assert/strict";
import { routingWords, type RoutingRun } from "./routing.ts";

const run = (failed: number, families: string[]): RoutingRun => ({
  when: "2026-11-21T09:00:00Z",
  status: failed ? "fail" : "pass",
  failed,
  warned: 3,
  accepted: 1,
  metric: { metric: 21, name: "Routing correctness", passed: failed === 0, short: [] },
  issues: families.map((f) => ({ check: `routing.${f}` })),
});

test("a passing suite, or one with warnings only, says nothing in the scan", () => {
  assert.equal(routingWords(run(0, [])), null);
});

test("gate failures are counted as decisions, one a family", () => {
  assert.equal(routingWords(run(1, ["own-trigger"])), "Routing: 1 decision needs you (1 request goes to the wrong skill or none). They're in Checks.");
  assert.equal(routingWords(run(4, ["own-trigger", "chains"])), "Routing: 2 decisions need you (4 requests go to the wrong skill or none). They're in Checks.");
});
