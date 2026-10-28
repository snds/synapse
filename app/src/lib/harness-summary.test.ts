// The Harnesses screen's summary (Sean's review, 2026-10-28): what waits for you comes first, and
// supply below 100% reads as information with what's missing, never as a failure to act on.
import assert from "node:assert/strict";
import { test } from "node:test";
import { needsYou, nothingWaits, supplyNote, waitingOnYou } from "./harness-summary.ts";
import { GLOSSARY } from "./glossary.ts";
import type { Harnesses, HarnessRow, RunRow } from "./harnesses.ts";

const run = (over: Partial<RunRow>): RunRow => ({
  run: "run-1", harness: "visual-qa.review", task: "", attempts: 1, result: "blocked",
  blocked: { reason: "needs-person" }, at: "2026-10-27T19:00:00Z", mode: "ship", proposals: [], decisions: {},
  criteria: [
    { id: "c1", level: "must", class: "measured", result: "pass", counted: true },
    { id: "c5", level: "must-not", class: "person", result: "not-run", counted: true },
  ],
  ...over,
});

const harness = (supply: number, gaps: string[] = []): HarnessRow => ({
  id: "h", title: "H", version: 3, domain: "quality", source: "the library", reviewed: true,
  coverage: { resolved: 1, gaps: gaps.length, task_bound: 0, project_bound: 0, supply_resolution: supply, unsupplied: [] },
  criteria: [{ id: "c3", level: "must", statement: "s", class: "measured", check: "x", built: true, counts: true, gaps }],
});

test("a run held for your decision lists the criteria still waiting", () => {
  assert.deepEqual(waitingOnYou(run({})), ["c5"]);
  assert.deepEqual(waitingOnYou(run({ decisions: { c5: { result: "pass", by: "owner", at: "now" } } })), []);
  assert.deepEqual(waitingOnYou(run({ result: "fail", blocked: null })), []);
  const untrusted = run({ criteria: [{ id: "c2", level: "must", class: "measured", result: "not-run", counted: false }] });
  assert.deepEqual(waitingOnYou(untrusted), ["c2"], "a check no trusted tool can decide goes to you");
});

test("the summary counts what waits for you, and only that", () => {
  const d: Harnesses = {
    harnesses: [], surfaces: [], proposals: [],
    runs: [run({}), run({ run: "run-2", result: "pass", blocked: null })],
    checks: [{ id: "a", rule: "r", reads: [], planted: 2, ok: true, problems: [] }],
    tools: [
      { tool: "vqa", implements: ["x"], hash: "h", trusted: false, trusted_by: null, why: "" },
      { tool: "t", implements: ["y"], hash: "h", trusted: true, trusted_by: "merge", why: "" },
    ],
  };
  const n = needsYou(d);
  assert.equal(n.decisions.length, 1);
  assert.deepEqual(n.untrusted, ["vqa"]);
  assert.equal(n.brokenChecks, 0, "checks passing their self-test aren't news");
  assert.ok(!nothingWaits(n));
  assert.ok(nothingWaits(needsYou({ ...d, runs: [], tools: [] })));
});

test("supply below 100% says it blocks nothing and names what's missing", () => {
  const low = supplyNote(harness(0.88, ["no knowledge here"]));
  assert.equal(low.pct, 88);
  assert.match(low.text, /blocks nothing/);
  assert.match(low.text, /c3/);
  assert.match(supplyNote(harness(1)).text, /Nothing to do/);
});

test("every glossary entry is a short plain sentence", () => {
  for (const [id, g] of Object.entries(GLOSSARY)) {
    assert.ok(g.term.length > 0 && g.means.length > 0, id);
    assert.ok(g.means.length <= 220, `${id}: ${g.means.length} characters is too long for hover help`);
    assert.ok(!/\b(TODO|TBD)\b/.test(g.means), id);
  }
});
