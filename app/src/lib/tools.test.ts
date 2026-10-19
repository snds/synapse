// Health's workspace tools (item 7): only the tools the workspace has are offered, a tool runs one
// run at a time, outcomes read in words, and only a run that writes asks first. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { busy, confirmText, lastRun, offered, outcome, type ToolInfo, type ToolJob } from "./tools.ts";

const tools: ToolInfo[] = [
  { name: "nightly", description: null, entry: "09-tools/nightly.py", runs: [
    { name: "check", description: null, safety: "read-only", network: false, timeout_s: 300 },
    { name: "rebuild", description: null, safety: "writes-workspace", network: false, timeout_s: 300 },
  ] },
  { name: "workspace-harness", description: null, entry: "09-tools/workspace-harness.py", runs: [
    { name: "full", description: null, safety: "read-only", network: false, timeout_s: 600 },
  ] },
];

const job = (over: Partial<ToolJob>): ToolJob => ({
  id: "run-1", tool: "nightly", run: "check", started: "2026-10-18T18:00:00-07:00", state: "done",
  safety: "read-only", network: false, timeout_s: 300, passed: true, exit_code: 0, timed_out: false,
  millis: 4200, stdout: "", stderr: "", issues: [], ...over,
});

test("only the tools and runs the workspace has are offered, in Health's order", () => {
  const o = offered(tools);
  assert.deepEqual(o.map((x) => `${x.tool} ${x.run}`), ["workspace-harness full", "nightly check", "nightly rebuild"]);
  assert.equal(o[2].info.safety, "writes-workspace");
});

test("a run's outcome in words", () => {
  assert.equal(outcome(job({})), "Passed in 4.2 s");
  assert.equal(outcome(job({ passed: false, exit_code: 1, millis: 61_000 })), "Failed (exit 1) in 61 s");
  assert.equal(outcome(job({ passed: false, timed_out: true, exit_code: null })), "Stopped at its 300 s limit");
  assert.equal(outcome(job({ state: "running", passed: null })), "Running…");
  assert.equal(outcome(job({ passed: false, exit_code: null, millis: null })), "Couldn't run");
  assert.equal(outcome(job({ millis: 600_000 })), "Passed in 10 min");
});

test("one run per tool: every run of a tool waits while one is going", () => {
  const jobs = [job({ id: "run-2", run: "rebuild", state: "running", passed: null }), job({})];
  assert.equal(busy(jobs, "nightly"), true);
  assert.equal(busy(jobs, "workspace-harness"), false);
  assert.equal(lastRun(jobs, "nightly", "check")?.id, "run-1", "the newest of that run");
});

test("only a run that writes asks first", () => {
  const [harness, check, rebuild] = offered(tools);
  assert.equal(confirmText(harness), null);
  assert.equal(confirmText(check), null);
  assert.match(confirmText(rebuild) ?? "", /not as a proposal/);
});
