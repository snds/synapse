// Import as a new workspace (Stage 3 item 6): each state lights the right step, costs read in
// words, and the review filter keeps what you asked for. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { decisionOf, filterFindings, folderName, progress, steps, tokens, withTrend, type Finding, type ImportInfo, type ScoreRow } from "./imports.ts";

const base: ImportInfo = { id: "imp-1", source: "/Users/x/team-notes", name: "team-notes", created: "2026-10-18T20:00:00-07:00", state: "preparing", passes: [] };

test("each state lights its step", () => {
  const at = (i: ImportInfo) => steps(i).map((s) => s.status);
  assert.deepEqual(at(base), ["current", "later", "later", "later", "later"]);
  assert.deepEqual(at({ ...base, state: "ready" }), ["done", "done", "current", "later", "later"]);
  assert.deepEqual(at({ ...base, state: "scanned" }), ["done", "done", "done", "current", "later"]);
  assert.deepEqual(at({ ...base, state: "written" }), ["done", "done", "done", "done", "done"]);
  // Stopped while reading, or while scanning.
  assert.deepEqual(at({ ...base, state: "failed" }), ["failed", "later", "later", "later", "later"]);
  assert.deepEqual(at({ ...base, state: "failed", estimate: { passes: 2, files: 9, tokens: 1 } }), ["done", "done", "failed", "later", "later"]);
  assert.equal(steps(base)[4].label, "Write and score");
});

test("costs and progress read in words", () => {
  assert.equal(tokens(5_770_000), "5.8m tokens");
  assert.equal(tokens(76_800), "77k tokens");
  assert.equal(tokens(427_300), "427k tokens");
  assert.equal(tokens(1_500), "1.5k tokens");
  assert.equal(tokens(1_400_000_000), "1.4b tokens");
  assert.equal(tokens(900), "900 tokens");
  const i: ImportInfo = { ...base, state: "scanning", passes: [
    { pass: "p1", label: "a", files: 3, state: "complete", cost_usd: 1.5 },
    { pass: "p2", label: "b", files: 3, state: "running" },
    { pass: "p3", label: "c", files: 3, state: "incomplete", cost_usd: 0.25 },
  ] };
  assert.deepEqual(progress(i), { ended: 2, total: 3, cost: 1.75 });
  assert.equal(folderName("/Users/x/team-notes/"), "team-notes");
  assert.equal(folderName("C:\\work\\notes"), "notes");
});

test("the review filter keeps what you asked for", () => {
  const f = (id: string): Finding => ({ id, scan: "s", category: "quality", severity: "low", confidence: "high", nodes: ["a.md"], summary: "", proposed_fix: "", fix_kind: "edit", source: "agent" });
  const all = [f("f1"), f("f2"), f("f3")];
  const review = { f1: { decision: "accept" as const, at: "" }, f3: { decision: "reject" as const, at: "" } };
  assert.equal(decisionOf(review, "f2"), "waiting");
  assert.deepEqual(filterFindings(all, review, "waiting").map((x) => x.id), ["f2"]);
  assert.deepEqual(filterFindings(all, review, "accept").map((x) => x.id), ["f1"]);
  assert.equal(filterFindings(all, review, "all").length, 3);
});

test("each scorecard knows the one before it from the same source", () => {
  const row = (at: string, source: string, failed: string[]): ScoreRow => ({ import: "i", name: "n", source, at, output: "/o", passed: 6, failed, tracked: 3 });
  const t = withTrend([row("2026-10-18T10:00", "/a", ["3 Structural validity"]), row("2026-10-18T12:00", "/a", []), row("2026-10-18T11:00", "/b", [])]);
  assert.deepEqual(t.map((r) => [r.at, r.before]), [["2026-10-18T12:00", 1], ["2026-10-18T11:00", undefined], ["2026-10-18T10:00", undefined]]);
});
