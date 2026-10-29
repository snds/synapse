// The Harnesses screen's summary (Sean's review, 2026-10-28): what waits for you comes first, and
// supply below 100% reads as information with what's missing, never as a failure to act on.
import assert from "node:assert/strict";
import { test } from "node:test";
import { codeSpans, heldReason, homeCount, homes, needsYou, proposalHarness, newestFirst, nothingWaits, resultWords, supplyNote, waitingOnYou } from "./harness-summary.ts";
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

test("a run held because its harness changed asks you nothing: no decision of yours can count", () => {
  const refused = { id: "c4", level: "must-not", class: "measured", result: "not-run" as const, counted: false, note: "not run: the harness isn't the reviewed one" };
  const changed = run({ blocked: { reason: "harness-changed", note: "edited outside review" }, criteria: [refused] });
  assert.equal(heldReason(changed), "harness-changed");
  assert.deepEqual(waitingOnYou(changed), []);
  // Runs gated before the reason existed said needs-person; every criterion's refusal still tells.
  const before = run({ criteria: [refused] });
  assert.equal(heldReason(before), "harness-changed");
  assert.deepEqual(waitingOnYou(before), []);
  assert.equal(heldReason(run({})), "needs-person");
  assert.equal(heldReason(run({ result: "pass", blocked: null })), null);
});

test("results read as words, runs read newest first, and notes lose their backticks", () => {
  assert.deepEqual(["pass", "fail", "not-run", "unknown"].map(resultWords), ["Passed", "Failed", "Not run", "Unclear"]);
  const order = newestFirst([
    run({ run: "a", at: "2026-10-23T03:31:02Z" }),
    run({ run: "b", at: "2026-10-23T03:31:10Z" }),
    run({ run: "c", at: "2026-10-22T19:58:00-07:00" }),
  ]).map((r) => r.run);
  assert.deepEqual(order, ["b", "a", "c"], "offsets are compared as moments, not as text");
  assert.deepEqual(codeSpans("no built-in check `vqa.ocr-match` here"), [
    { code: false, text: "no built-in check " },
    { code: true, text: "vqa.ocr-match" },
    { code: false, text: " here" },
  ]);
});

test("the summary counts what waits for you, and only that", () => {
  const d: Harnesses = {
    harnesses: [], surfaces: [], proposals: [],
    runs: [run({}), run({ run: "run-2", result: "pass", blocked: null })],
    checks: [{ id: "a", rule: "r", reads: [], planted: 2, ok: true, problems: [] }],
    tools: [
      { tool: "vqa", implements: ["x"], hash: "h", trusted: false, trusted_by: null, why: "", manifest: "", entry: "", files: [] },
      { tool: "t", implements: ["y"], hash: "h", trusted: true, trusted_by: "merge", why: "", manifest: "", entry: "", files: [] },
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

test("no ask shows only on Harnesses: each has a project or the Workspace entry (plan 14 §12.3)", () => {
  const app = "07-projects/26-app/SESSION-STATE.md";
  const d: Harnesses = {
    harnesses: [], surfaces: [], checks: [],
    runs: [
      run({ run: "run-a", project: app, item: "i-tray" }),
      run({ run: "run-b", project: null }),
      run({ run: "run-c", project: "07-projects/99-gone/SESSION-STATE.md" }),
      run({ run: "run-d", project: app, harness: "research.summary", result: "pass", blocked: null }),
    ],
    tools: [
      { tool: "colors", implements: ["c3"], hash: "x", trusted: false, trusted_by: null, why: "", manifest: "", entry: "", files: [] },
      { tool: "links", implements: ["c4"], hash: "y", trusted: true, trusted_by: "you", why: "", manifest: "", entry: "", files: [] },
    ],
    proposals: [
      { id: "p1", title: "⚑ Harness research.summary: what changes", state: "pending", created: "" },
      { id: "p2", title: "Harness nobody.uses", state: "pending", created: "" },
    ],
  };
  const h = homes(d, [app]);
  const inApp = h.projects.get(app)!;
  assert.deepEqual(inApp.decisions.map((x) => x.run.run), ["run-a"]);
  assert.deepEqual(inApp.proposals.map((p) => p.id), ["p1"], "a change shows where its harness is used");
  assert.deepEqual(h.workspace.decisions.map((x) => x.run.run), ["run-b", "run-c"], "no project, or one not here");
  assert.deepEqual(h.workspace.untrusted.map((t) => t.tool), ["colors"]);
  assert.deepEqual(h.workspace.proposals.map((p) => p.id), ["p2"]);
  // Every thing Harnesses would list as waiting for you has a home.
  const n = needsYou(d);
  const homed = homeCount(h.workspace) + [...h.projects.values()].reduce((t, x) => t + x.decisions.length, 0);
  assert.equal(n.decisions.length + n.untrusted.length + h.workspace.proposals.length, homed);
  for (const p of d.proposals) assert.ok(h.workspace.proposals.includes(p) || [...h.projects.values()].some((x) => x.proposals.includes(p)), p.id);
  assert.equal(proposalHarness({ title: "Harness visual-qa.review: runs it would change" }), "visual-qa.review");
  assert.equal(proposalHarness({ title: "Add i-x to checklist.md" }), null);
});

test("a calibration round is due on the cadence, counted from the last round (D158)", async () => {
  const { calibrationDue } = await import("./harness-summary.ts");
  const round = (date: string) => ({ tool: "vqa", date, raised: 1, partly: 0, missed: 0, weakest: null, leaks: 0, line: "" });
  const row = (dates: string[]) => ({ tool: "vqa", rounds: dates.map(round) });
  const today = new Date(2026, 10, 27); // 27 November
  assert.ok(calibrationDue(row([]), "monthly", today), "no round yet");
  assert.ok(calibrationDue(row(["2026-10-28"]), "monthly", today), "30 days on");
  assert.ok(!calibrationDue(row(["2026-10-29"]), "monthly", today));
  assert.ok(!calibrationDue(row([]), "off", today));
  assert.ok(calibrationDue(row(["2026-11-20"]), "weekly", today));
});
