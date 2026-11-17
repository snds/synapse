// The diagram's side column (Stage L L4.7 and L4.5; SY-41's node panel, SY-43's blocked gate):
// what each kind of node shows, its edges in words, the chat's scope, and a held node's detail
// and ways out, from the sample service's graphs, runs and run records.
import assert from "node:assert/strict";
import { test } from "node:test";
import { sampleHarnessGraphs } from "../mock/harness-graphs.ts";
import { sampleHarnessLastRun } from "../mock/harness-runs.ts";
import { sampleHarnesses } from "../mock/harnesses.ts";
import {
  checkOf, decidedWords, workFile, edgeLines, fixPrompt, foundLines, holdOf, holdSource, nodeChatScope, nodeFacts, overrideReason, panelOverline, stoppingStep,
} from "./harness-panel.ts";

const spec = sampleHarnessGraphs["design-system.component-spec"];
const research = sampleHarnessGraphs["research.finding"];
const node = (g: typeof spec, id: string) => {
  const n = g.nodes.find((x) => x.id === id);
  assert.ok(n, id);
  return n;
};
const label = (facts: { label: string; value: string }[], l: string) => facts.find((f) => f.label === l)?.value;

test("a read shows its file, its hash once read, its place in the load chain and its source", () => {
  const n = node(spec, "read:03-skills/design-system-ops/SKILL.md");
  const facts = nodeFacts(n, { hash: "0123456789abcdef0123" });
  assert.equal(label(facts, "File"), "03-skills/design-system-ops/SKILL.md");
  assert.equal(label(facts, "Hash"), "0123456789ab");
  assert.equal(label(facts, "What it is"), "The hub that loads first, read before the work.");
  assert.equal(label(facts, "Source"), "Source team-skills");
  assert.equal(label(nodeFacts(n), "Hash"), undefined, "no hash until the file is read");
});

test("a read the workspace lacks says what it needs, with no file", () => {
  const n = node(research, "need:research-hub");
  const facts = nodeFacts(n);
  assert.equal(label(facts, "File"), undefined);
  assert.equal(label(facts, "Needs"), "no hub for the research area here");
});

test("a gate shows its criterion and the check that decides it", () => {
  const facts = nodeFacts(node(spec, "gate:c4"));
  assert.equal(label(facts, "Criterion"), "c4 // must");
  assert.equal(label(facts, "Check"), "values.on-token");
  assert.equal(label(facts, "Decided by"), "A check decides it.");
  assert.equal(label(nodeFacts(node(spec, "gate:c1")), "Decided by"), "A judge decides it, shown, not counted.");
  assert.equal(label(nodeFacts(node(spec, "gate:c8")), "Criterion"), "c8 // must not");
  assert.equal(checkOf(node(spec, "gate:c8")), "the owner");
});

test("a tool shows its name and whether the workspace supplies it", () => {
  const built = nodeFacts(node(spec, "tool:values.on-token"));
  assert.equal(label(built, "Tool"), "sy check values.on-token");
  assert.equal(label(built, "Supply"), "Supplied");
  assert.equal(label(built, "Source"), "Built into Synapse");
  assert.equal(label(nodeFacts(node(spec, "tool:ds.spec-anatomy")), "Supply"), "Missing");
});

test("a step says what it does, and the overline names the kind and state", () => {
  const n = node(research, "step:work");
  assert.match(label(nodeFacts(n), "What it does") ?? "", /^A finding written up/);
  assert.equal(panelOverline(node(spec, "gate:c4")), "Gate // SELECTED");
  assert.equal(panelOverline(n, "blocked"), "Step // BLOCKED");
});

test("a node's edges read in words, incoming first", () => {
  const lines = edgeLines(spec, "gate:c4");
  assert.deepEqual(
    lines.map((l) => [l.way, l.words]),
    [
      ["in", "Checked after Self-check"],
      ["out", "Calls sy check values.on-token"],
    ],
  );
  assert.ok(edgeLines(research, "step:self-check").some((l) => l.words === "Context from Make the finding"));
});

test("Ask about this scopes the chat to the node's file, else the harness's file", () => {
  const read = nodeChatScope(node(spec, "read:03-skills/design-system-ops/SKILL.md"), { id: spec.harness, file: null });
  assert.equal(read?.item, "03-skills/design-system-ops/SKILL.md");
  assert.equal(read?.title, "design-system-ops skill (read)");
  const gate = nodeChatScope(node(spec, "gate:c4"), { id: spec.harness, file: "harnesses/component-spec.harness.md" }, "fix it");
  assert.equal(gate?.item, "harnesses/component-spec.harness.md");
  assert.equal(gate?.label, "this gate");
  assert.equal(gate?.prompt, "fix it");
  assert.equal(gate?.key, "harness:design-system.component-spec:gate:c4");
  assert.equal(nodeChatScope(node(spec, "gate:c4"), { id: spec.harness, file: null }), null, "a library harness has no workspace file");
  assert.equal(nodeChatScope(node(spec, "gate:c4"), { id: spec.harness, file: "../outside.md" }), null);
});

const blocked = sampleHarnessLastRun("design-system.component-spec", undefined).run!;
const record = sampleHarnesses.runs.find((r) => r.run === blocked.run)!;

test("a failed check's gate: why, the evidence, and Fix or Override", () => {
  const h = holdOf(blocked, node(spec, "gate:c4"), record);
  assert.ok(h);
  assert.equal(h.kind, "gate");
  assert.equal(h.ways, "override");
  assert.equal(h.why, "The check found 3 problems.");
  assert.equal(h.found.length, 3);
  assert.equal(h.found[0], "states.hover.fill uses the primitive blue-500");
  assert.equal(h.shut, null);
  assert.equal(h.step?.tool, "sy check values.on-token");
  assert.equal(holdSource(h, () => "18:42:00"), "From sy check values.on-token at 18:42:00. Overrides need a reason.");
  assert.match(fixPrompt(node(spec, "gate:c4"), h, { id: spec.harness }), /\(c4\) blocked the work\. What the check found: states\.hover\.fill.*as a proposal I can review\.$/);
});

test("a criterion only a person decides: It meets this or It doesn't, no override", () => {
  const h = holdOf(blocked, node(spec, "gate:c8"), record);
  assert.ok(h);
  assert.equal(h.ways, "person");
  assert.equal(h.found.length, 0);
  assert.equal(h.why, "Only you can decide this. The run waits until you do.");
});

test("no record of the run: the gate shows, but takes no decision", () => {
  const h = holdOf(blocked, node(spec, "gate:c4"), undefined);
  assert.ok(h);
  assert.match(h.shut ?? "", /record isn't in this workspace/);
  assert.equal(h.why, "The gate stopped the run here.");
});

test("a run held because its harness changed takes no decision", () => {
  const changed = { ...record, blocked: { reason: "harness-changed" } };
  assert.match(holdOf(blocked, node(spec, "gate:c4"), changed)?.shut ?? "", /harness changed since review/);
});

test("a decision already recorded shows instead of the ways out", () => {
  const decided = { ...record, decisions: { c4: { result: "pass", by: "owner", at: "2026-11-16T18:44:00+00:00", note: "tokens land next release" } } };
  const h = holdOf(blocked, node(spec, "gate:c4"), decided)!;
  assert.equal(decidedWords(h.decided!, "18:44"), "Passed by you at 18:44: tokens land next release. It counts the next time the run is gated.");
});

test("only a node the run left blocked is held", () => {
  assert.equal(holdOf(blocked, node(spec, "step:self-check"), record), null, "ran");
  assert.equal(holdOf(blocked, node(spec, "gate:c1"), record), null, "skipped");
});

test("Synapse's write pause shows at the work step, with no way to override it", () => {
  const view = sampleHarnessLastRun("research.finding", undefined);
  const paused = sampleHarnessLastRun("research.finding", view.runs[1].run).run!;
  const h = holdOf(paused, node(research, "step:work"));
  assert.ok(h);
  assert.equal(h.kind, "pause");
  assert.equal(h.ways, "none");
  assert.match(h.why, /paused Edit notes\/finding\.md\. It goes on once the file is free\.$/);
  assert.equal(stoppingStep(paused, "step:work")?.gate, "sy.pause");
});

test("a check's note splits into the lines it found", () => {
  assert.deepEqual(foundLines("a; b ;  c"), ["a", "b", "c"]);
  assert.deepEqual(foundLines(undefined), []);
});

test("an override needs a reason in a few words", () => {
  assert.equal(overrideReason("  ").ok, false);
  assert.equal(overrideReason("ok").ok, false);
  assert.deepEqual(overrideReason("  the tokens  land next release "), { ok: true, note: "the tokens land next release" });
  assert.equal(overrideReason("x".repeat(501)).ok, false);
});

test("Fix starts the chat at the file the run's work was written to", () => {
  assert.equal(workFile(blocked), "specs/button.md");
  assert.equal(workFile({ ...blocked, steps: blocked.steps.filter((s) => s.hook === "Stop") }), null);
});
