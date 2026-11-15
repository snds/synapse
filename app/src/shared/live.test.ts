// What is running now. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { live, share } from "./live.ts";

test("nothing running, nothing live", () => {
  assert.deepEqual(live({}), []);
  assert.deepEqual(live({ fixes: [{ id: "fix-1", state: "done", files: 3, results: [1, 2, 3] }], imports: [{ id: "i", name: "vault", state: "scanned", passes: [] }], tools: [{ id: "run-1", tool: "nightly", run: "check", state: "done" }], reading: null }), []);
});

test("an agent fix: n of m, and what's left once it's asked to stop", () => {
  const [running] = live({ fixes: [{ id: "fix-2", state: "running", files: 55, results: Array(12).fill(0), in_progress: ["a.md", "b.md"] }] });
  assert.deepEqual(running, { kind: "fix", id: "fix-2", done: 12, of: 55, stopping: false, left: 2 });
  assert.equal(share(running), 12 / 55);
  const [stopping] = live({ fixes: [{ id: "fix-2", state: "stopping", files: 55, results: Array(12).fill(0), in_progress: ["a.md", "b.md"] }] });
  assert.ok(stopping.kind === "fix");
  assert.equal(stopping.stopping, true);
  assert.equal(stopping.left, 2);
  // Stopped, interrupted and failed runs aren't running.
  for (const state of ["done", "stopped", "interrupted", "failed"]) assert.deepEqual(live({ fixes: [{ id: "x", state, files: 1, results: [] }] }), []);
});

test("an import's scan: the pass it is on, counted from 1", () => {
  const passes = (states: string[]) => states.map((state) => ({ state }));
  const scan = (states: string[]) => live({ imports: [{ id: "imp-1", name: "Research vault", state: "scanning", passes: passes(states) }] })[0];
  assert.deepEqual(scan(["complete", "running", "waiting", "waiting", "waiting"]), { kind: "scan", id: "imp-1", name: "Research vault", pass: 2, of: 5 });
  assert.equal(share(scan(["complete", "running", "waiting", "waiting", "waiting"])), 1 / 5);
  const first = scan(["running", "waiting"]);
  assert.ok(first.kind === "scan");
  assert.equal(first.pass, 1);
  // Between the last pass ending and the import moving on, it still reads as the last pass.
  const last = scan(["complete", "incomplete", "failed"]);
  assert.ok(last.kind === "scan");
  assert.equal(last.pass, 3);
  // Only a scan is live: reading the folder and waiting for a yes are not.
  for (const state of ["preparing", "ready", "scanned", "written", "failed"]) assert.deepEqual(live({ imports: [{ id: "i", name: "n", state, passes: passes(["running"]) }] }), []);
});

test("a tool run and a read of the workspace", () => {
  assert.deepEqual(live({ tools: [{ id: "run-3", tool: "workspace-doctor", run: "check", state: "running" }] }), [{ kind: "tool", id: "run-3", tool: "workspace-doctor", run: "check" }]);
  assert.deepEqual(live({ reading: { workspace: "workspace" } }), [{ kind: "read", workspace: "workspace" }]);
  // The first read, before the workspace's name is known.
  assert.deepEqual(live({ reading: {} }), [{ kind: "read", workspace: undefined }]);
  assert.equal(share({ kind: "tool", id: "r", tool: "t", run: "r" }), null);
  assert.equal(share({ kind: "read" }), null);
});

test("the order: a fix, then a scan, then a tool, then the read", () => {
  const all = live({
    reading: { workspace: "workspace" },
    tools: [{ id: "run-3", tool: "nightly", run: "check", state: "running" }],
    imports: [{ id: "imp-1", name: "vault", state: "scanning", passes: [{ state: "running" }] }],
    fixes: [{ id: "fix-1", state: "done", files: 2, results: [1, 2] }, { id: "fix-2", state: "running", files: 4, results: [1] }],
  });
  assert.deepEqual(all.map((l) => l.kind), ["fix", "scan", "tool", "read"]);
});
