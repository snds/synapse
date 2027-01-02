// The numbers beside the places (Y-01). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { navCounts, type NavInput } from "./nav-counts.ts";

const issue = (check: string, severity: "critical" | "high" | "medium" | "low" | "info") => ({ check, severity });
const held = (project: string | null) => ({
  run: "r", task: "t", at: "2026-10-28T10:00:00Z", result: "blocked", blocked: { reason: "needs-person" },
  criteria: [{ id: "c", level: "must", class: "person", result: "not-run", counted: false }], decisions: {}, project,
});

const full: NavInput = {
  overview: {
    issues: [issue("links.resolve", "critical"), issue("skills.spec", "high"), issue("skills.spec", "medium"), issue("batons.size", "high"), issue("batons.index", "info")],
    coverage: { files: 1900 },
    // Upkeep is the app's own (D193): its issues aren't yours.
    upkeep: { "batons.size": "moved to history", "batons.index": "rebuilt" },
  },
  skills: [1, 2, 3],
  harnesses: {
    harnesses: [1, 2],
    runs: [held("07-projects/a/SESSION-STATE.md"), held("07-projects/a/SESSION-STATE.md"), held(null), held("07-projects/gone/SESSION-STATE.md")],
    tools: [{ trusted: true }, { trusted: false }],
    proposals: [1],
  },
  projects: [{ path: "07-projects/a/SESSION-STATE.md" }, { path: "07-projects/b/SESSION-STATE.md" }],
  agents: [{ id: "claude-code", label: "Claude Code", detected: true }, { id: "codex", label: "Codex", detected: false }, { id: "cursor", label: "Cursor", detected: true }],
  imports: [{ state: "scanned" }, { state: "written" }, { state: "failed" }],
  update: true,
};

test("every count is what the app read", () => {
  const n = navCounts(full);
  // Checks counts checks that are yours (links.resolve, skills.spec), not their three issues.
  assert.deepEqual(n.counts, { checks: 2, knowledge: 1900, skills: 3, projects: 2, imports: 2, harnesses: 2 });
  // Overview and History never have one.
  assert.equal("overview" in n.counts, false);
  assert.equal("history" in n.counts, false);
});

test("the rail's marks: urgent checks that are yours, harness changes and checkers, runs held in a project", () => {
  // Checks: critical and high, without upkeep's high. Harnesses: 1 change + 1 checker waiting for
  // trust + the two held runs with no project here (the one with none, the one gone). Projects: the
  // two runs held in a project that is here.
  assert.deepEqual(navCounts(full).marks, { checks: 2, harnesses: 4, projects: 2 });
});

test("a mark at zero is absent, not a 0", () => {
  const calm = navCounts({ ...full, overview: { ...full.overview!, issues: [issue("skills.spec", "low")] }, harnesses: { harnesses: [1], runs: [], tools: [{ trusted: true }], proposals: [] } });
  assert.deepEqual(calm.marks, {});
  assert.equal(calm.counts.checks, 1);
});

test("the agent apps found here, in the catalog's order", () => {
  assert.deepEqual(navCounts(full).agents, [{ id: "claude-code", label: "Claude Code" }, { id: "cursor", label: "Cursor" }]);
  assert.deepEqual(navCounts({}).agents, []);
});

test("no counts while the workspace is first read, or after a failed read", () => {
  const n = navCounts({ ...full, overview: undefined });
  assert.deepEqual(n.counts, {});
  assert.deepEqual(n.marks, {});
  // The agent apps and the update mark don't come from the workspace.
  assert.equal(n.agents.length, 2);
  assert.equal(n.update, true);
});

test("no counts in an empty workspace", () => {
  const n = navCounts({ ...full, overview: { issues: [], coverage: { files: 0 } } });
  assert.deepEqual(n.counts, {});
  assert.deepEqual(n.marks, {});
});

test("a list not read yet gives no number", () => {
  const n = navCounts({ overview: full.overview });
  assert.deepEqual(n.counts, { checks: 2, knowledge: 1900 });
  assert.deepEqual(n.marks, { checks: 2 });
  assert.equal(n.update, false);
  // Runs held can't be placed in a project before the projects are read.
  assert.equal(navCounts({ overview: full.overview, harnesses: full.harnesses }).marks.projects, undefined);
});

test("the Checks item says the Checks page's own Failing count when it is known", () => {
  assert.equal(navCounts({ ...full, failing: 6 }).counts.checks, 6);
  // Still none while the workspace is read.
  assert.equal(navCounts({ failing: 6 }).counts.checks, undefined);
});

test("what can wait is a needs-you count beside the place that lists it (Synapse 4)", () => {
  const harnessChange = { id: "002-harness", state: "proposed" };
  const n = navCounts({
    ...full,
    harnesses: { ...full.harnesses!, proposals: [harnessChange] },
    proposals: [{ id: "001-fix", state: "proposed" }, { id: "003-fix" }, { id: "004-fix", state: "applied" }, harnessChange],
    setup: [{ state: "waiting" }, { state: "applied" }],
  });
  // Two fixes still proposed; the harness change is Harnesses' own, the applied fix waits on nobody.
  // Harnesses: the change, the checker, and the two held runs no project here holds.
  assert.deepEqual(n.waiting, { checks: 2, harnesses: 4, projects: 2, settings: 1 });
  // Nothing waits: no needs-you count anywhere.
  assert.deepEqual(navCounts({ overview: full.overview }).waiting, {});
  // Setup changes are the app's own upkeep: they wait even before the workspace is read.
  assert.deepEqual(navCounts({ setup: [{ state: "waiting" }] }).waiting, { settings: 1 });
});

test("a held run with no project here is counted on Harnesses, where its Decide goes (Synapse 4)", () => {
  const only = (runs: ReturnType<typeof held>[]) => ({ ...full.harnesses!, runs, tools: [], proposals: [] });
  // No project: Harnesses, never Projects.
  const none = navCounts({ ...full, harnesses: only([held(null)]) });
  assert.equal(none.waiting.harnesses, 1);
  assert.equal(none.marks.harnesses, 1);
  assert.equal(none.waiting.projects, undefined);
  // A project that isn't here: Harnesses too.
  assert.equal(navCounts({ ...full, harnesses: only([held("07-projects/gone/SESSION-STATE.md")]) }).waiting.harnesses, 1);
  // A project that is here: Projects only.
  const here = navCounts({ ...full, harnesses: only([held("07-projects/a/SESSION-STATE.md")]) });
  assert.equal(here.waiting.projects, 1);
  assert.equal(here.waiting.harnesses, undefined);
  // Before the projects are read: a run with no project still counts; one with a project waits for the list.
  const early = navCounts({ overview: full.overview, harnesses: only([held(null), held("07-projects/a/SESSION-STATE.md")]) });
  assert.equal(early.waiting.harnesses, 1);
  assert.equal(early.waiting.projects, undefined);
});

test("Checks wait for the choices only you can make and the app's own drafts, not what an agent asked", () => {
  const proposals = [{ id: "own", state: "proposed" }, { id: "asked", state: "proposed", asked: { by: "codex" } }];
  assert.equal(navCounts({ ...full, proposals, choices: 2 }).waiting.checks, 3);
  assert.equal(navCounts({ ...full, proposals: [proposals[1]], choices: 0 }).waiting.checks, undefined);
});
