// History's one list. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { activity, activityCounts, byDay, since, startOfDay } from "./activity.ts";

const input = {
  overrides: [{ id: "ovr-2", at: "2026-10-29T18:00:00Z", gate: "H25" }, { id: "ovr-1", at: "2026-10-27T09:00:00Z", gate: "GATE" }],
  fixes: [{ id: "fix-1", started: "2026-10-29T19:30:00Z", state: "done" }],
  tools: [{ id: "run-2", started: "2026-10-28T12:00:00Z", tool: "nightly" }, { id: "run-1", started: "2026-10-29T18:00:00Z", tool: "workspace-doctor" }],
  checks: [{ at: "2026-10-29T20:00:00Z", critical: 0 }, { at: "2026-10-26T20:00:00Z", critical: 1 }],
};

test("four lists as one, newest first", () => {
  const rows = activity(input);
  assert.deepEqual(rows.map((r) => r.id), [
    "check:2026-10-29T20:00:00Z", "fix:fix-1",
    // At the same moment: what you did, then what ran.
    "override:ovr-2", "tool:run-1",
    "tool:run-2", "override:ovr-1", "check:2026-10-26T20:00:00Z",
  ]);
  assert.equal(new Set(rows.map((r) => r.id)).size, rows.length);
});

test("each row carries the record it came from", () => {
  const rows = activity(input);
  const o = rows.find((r) => r.kind === "override");
  assert.ok(o?.kind === "override");
  assert.equal(o.override.gate, "H25");
  assert.equal(o.at, Date.parse("2026-10-29T18:00:00Z"));
  const t = rows.find((r) => r.kind === "tool");
  assert.ok(t?.kind === "tool");
  assert.equal(t.job.tool, "workspace-doctor");
});

test("the chips narrow it: overrides, runs (fixes and tools), checks", () => {
  assert.deepEqual(activity(input, "overrides").map((r) => r.kind), ["override", "override"]);
  assert.deepEqual(activity(input, "runs").map((r) => r.kind), ["fix", "tool", "tool"]);
  assert.deepEqual(activity(input, "checks").map((r) => r.kind), ["check", "check"]);
  assert.deepEqual(activityCounts(activity(input)), { all: 7, overrides: 2, runs: 3, checks: 2 });
});

test("lists not read yet are left out, and so is a record with no time", () => {
  assert.deepEqual(activity({}), []);
  assert.deepEqual(activity({ overrides: input.overrides }).map((r) => r.kind), ["override", "override"]);
  assert.deepEqual(activity({ fixes: [{ id: "fix-9", started: "soon" }] }), []);
});

test("today is the list since local midnight, and days group under their midnight", () => {
  const rows = activity(input);
  const now = Date.parse("2026-10-29T21:00:00Z");
  const today = since(rows, startOfDay(now));
  assert.ok(today.length >= 1 && today.length < rows.length);
  assert.ok(today.every((r) => r.at >= startOfDay(now)));
  const days = byDay(rows);
  assert.equal(days.reduce((n, d) => n + d.rows.length, 0), rows.length);
  // Newest day first, and each row is under its own day.
  for (let i = 1; i < days.length; i++) assert.ok(days[i - 1].day > days[i].day);
  for (const d of days) for (const r of d.rows) assert.equal(startOfDay(r.at), d.day);
  assert.equal(new Date(startOfDay(now)).getHours(), 0);
});
