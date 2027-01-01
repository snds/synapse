// What waits on you, and which of it shows first (Y-04). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { heldReason, needsYou, waitingCount, waitingOnYou, type Call, type Run, type Waiting } from "./needs-you.ts";

const call = (n: number, deadline: number): Call => ({ n, service: "linear", identity: "linear-personal", tool: "create_issue", deadline });
const person = (id: string) => ({ id, level: "must", class: "person", result: "not-run", counted: false });
const run = (id: string, at: string, over: Partial<Run> = {}): Run => ({
  run: id, task: `task ${id}`, at, result: "blocked", blocked: { reason: "needs-person" }, criteria: [person("reads-true")], decisions: {}, project: "07-projects/26-app/SESSION-STATE.md", ...over,
});

const everything: Waiting = {
  calls: [call(2, 9000), call(1, 5000)],
  proposals: [
    { id: "001-fix", title: "Fix 1 issue in 1 file", state: "proposed" },
    { id: "002-harness", title: "Harness research.finding v2", state: "proposed" },
    { id: "003-old", title: "Applied last week", state: "applied" },
    { id: "004-fix", title: "Quote 2 values", state: "proposed" },
  ],
  harnessChanges: [{ id: "002-harness", title: "Harness research.finding v2", state: "proposed" }],
  setup: [
    { id: "req-1", installer: "plugin", state: "applied", created: 10 },
    { id: "req-2", installer: "projects-pointer", state: "waiting", created: 20 },
  ],
  runs: [run("run-a", "2026-10-28T10:00:00Z"), run("run-b", "2026-10-29T10:00:00Z"), run("run-passed", "2026-10-30T10:00:00Z", { result: "pass", blocked: null })],
};

test("nothing read, nothing waits", () => {
  assert.deepEqual(needsYou({}), { first: null, rest: [], more: 0 });
  assert.equal(waitingCount(needsYou({})), 0);
});

test("the priority: a call, then proposals, then setup changes, then held runs", () => {
  const n = needsYou(everything);
  assert.equal(n.first?.kind, "call");
  assert.deepEqual(n.rest.map((r) => r.kind), ["proposals", "setup", "runs"]);
  // // +n counts the things of the other kinds: 3 proposals, 1 setup change, 2 runs.
  assert.equal(n.more, 6);
  assert.equal(waitingCount(n), 8);
});

test("a paused write waits after a call and ahead of what can be reviewed any time", () => {
  const pause = { session: "cx-1", surface: "codex", control: "advised", path: "src/main.rs", holder: "cc-1", holder_surface: "claude-code", why: "", held_s: 60 };
  const n = needsYou({ ...everything, pauses: [pause] });
  assert.deepEqual([n.first?.kind, ...n.rest.map((r) => r.kind)], ["call", "pause", "proposals", "setup", "runs"]);
  assert.equal(needsYou({ pauses: [pause] }, { pauses: true }).first, null, "not where Coordination lists it");
  assert.equal(needsYou({ pauses: [] }).first, null);
});

test("the call shown is the one that runs out first", () => {
  const n = needsYou(everything);
  assert.ok(n.first?.kind === "call");
  assert.equal(n.first.call.n, 1);
  assert.equal(n.first.count, 2);
});

test("proposals: fixes and harness changes apart, the first two titles, and where See all goes", () => {
  const n = needsYou({ proposals: everything.proposals, harnessChanges: everything.harnessChanges });
  assert.ok(n.first?.kind === "proposals");
  // The harness change is in both lists; it is counted once, as a harness change. Applied ones don't wait.
  assert.equal(n.first.count, 3);
  assert.equal(n.first.fixes, 2);
  assert.equal(n.first.harnessChanges, 1);
  assert.deepEqual(n.first.first, { id: "001-fix", title: "Fix 1 issue in 1 file", state: "proposed", harness: false });
  assert.deepEqual(n.first.titles, ["Fix 1 issue in 1 file", "Quote 2 values"]);
  assert.equal(n.first.all, "fixes");
  assert.equal(n.more, 0);

  const onlyChanges = needsYou({ proposals: [everything.proposals![1]], harnessChanges: everything.harnessChanges });
  assert.ok(onlyChanges.first?.kind === "proposals");
  assert.equal(onlyChanges.first.all, "harnesses");
  assert.equal(onlyChanges.first.first.harness, true);
});

test("setup changes: only the ones still waiting", () => {
  const n = needsYou({ setup: everything.setup });
  assert.ok(n.first?.kind === "setup");
  assert.equal(n.first.count, 1);
  assert.equal(n.first.first.id, "req-2");
  assert.equal(needsYou({ setup: [everything.setup![0]] }).first, null);
});

test("runs to decide: held for a person, newest first", () => {
  const n = needsYou({ runs: everything.runs });
  assert.ok(n.first?.kind === "runs");
  assert.equal(n.first.count, 2);
  assert.equal(n.first.run.run, "run-b");
  assert.deepEqual(n.first.criteria, ["reads-true"]);
});

test("a kind's own place doesn't show it again: the next kind shows, or nothing", () => {
  // On Fixes' Waiting chip the fixes are on the page; the harness change still waits.
  const onFixes = needsYou({ proposals: everything.proposals, harnessChanges: everything.harnessChanges }, { fixes: true });
  assert.ok(onFixes.first?.kind === "proposals");
  assert.equal(onFixes.first.count, 1);
  assert.equal(onFixes.first.all, "harnesses");
  // On Harnesses' Proposed section, and with the fixes listed too, nothing is left of the kind.
  assert.equal(needsYou({ proposals: everything.proposals, harnessChanges: everything.harnessChanges }, { fixes: true, harnessChanges: true }).first, null);
  // On Upkeep's details the setup change is on the page: the block shows what comes next.
  assert.equal(needsYou({ setup: everything.setup, runs: everything.runs }, { setup: true }).first?.kind, "runs");
  // On a run's own detail that run isn't shown; the other one is.
  const onRun = needsYou({ runs: everything.runs }, { run: "run-b" });
  assert.ok(onRun.first?.kind === "runs");
  assert.equal(onRun.first.run.run, "run-a");
  assert.equal(onRun.first.count, 1);
  // While the Ask first layer is open, the calls are in it.
  assert.equal(needsYou(everything, { calls: true }).first?.kind, "proposals");
  // What a place lists is in neither the block nor its // +n.
  assert.equal(needsYou(everything, { calls: true, setup: true }).more, 2);
});

test("a run waits only for a person's criteria nobody has decided", () => {
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z")), ["reads-true"]);
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z", { decisions: { "reads-true": { result: "pass" } } })), []);
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z", { criteria: [{ ...person("nice"), level: "should" }] })), []);
  // A measured criterion no trusted check can decide goes to you; a counted one doesn't.
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z", { criteria: [{ id: "m", level: "must", class: "measured", result: "not-run", counted: false }] })), ["m"]);
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z", { criteria: [{ id: "m", level: "must", class: "measured", result: "not-run", counted: true }] })), []);
  assert.deepEqual(waitingOnYou(run("r", "2026-10-28T10:00:00Z", { result: "fail", blocked: null })), []);
});

test("a run held because its harness changed asks nothing of you", () => {
  const refused = { ...person("a"), note: "not run: the harness isn't the reviewed one" };
  const r = run("r", "2026-10-28T10:00:00Z", { criteria: [refused, { ...refused, id: "b" }] });
  assert.equal(heldReason(r), "harness-changed");
  assert.deepEqual(waitingOnYou(r), []);
  assert.equal(heldReason(run("r", "2026-10-28T10:00:00Z")), "needs-person");
  assert.equal(heldReason(run("r", "2026-10-28T10:00:00Z", { result: "pass" })), null);
  assert.equal(needsYou({ runs: [r] }).first, null);
});

test("the desktop block shows everywhere for a call, and on the Overview only for what can wait (Synapse 4)", async () => {
  const { blockShows } = await import("./needs-you.ts");
  const call = { kind: "call", count: 1, call: { n: 1, service: "linear", identity: "me", tool: "create_issue", deadline: 1 } } as const;
  const setup = { kind: "setup", count: 1, first: { id: "r", installer: "i", state: "waiting", created: 1 } } as const;
  assert.equal(blockShows(call, false), true);
  assert.equal(blockShows(call, true), true);
  assert.equal(blockShows(setup, false), false);
  assert.equal(blockShows(setup, true), true);
  assert.equal(blockShows(null, true), false);
});
