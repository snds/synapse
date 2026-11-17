// The last-run view (Stage L L4.4, SY-42): replay frames from the service's laid-out run, closed
// groups taking their members' states, the edges the run went along, the pulse, and the words.
import assert from "node:assert/strict";
import { test } from "node:test";
import { sampleHarnessGraphs } from "../mock/harness-graphs.ts";
import { sampleHarnessLastRun } from "../mock/harness-runs.ts";
import { diagram, startCollapsed } from "./harness-diagram.ts";
import { boxStates, boxesOf, edgeRan, frame, pulseEdges, resultWord, runNumber, stepWords, summary } from "./harness-run.ts";

const graph = sampleHarnessGraphs["research.finding"];
const view = sampleHarnessLastRun("research.finding", undefined);
const last = view.run!;
const titleOf = (id: string) => graph.nodes.find((n) => n.id === id)?.title;

test("the last run is the newest, and the runs are numbered oldest first", () => {
  assert.equal(last.run, view.runs[0].run);
  assert.equal(runNumber(view, last.run), 2);
  assert.equal(runNumber(view, view.runs[1].run), 1);
  const older = sampleHarnessLastRun("research.finding", view.runs[1].run).run!;
  assert.equal(older.result, "blocked");
  assert.equal(sampleHarnessLastRun("design-system.component-spec", undefined).run, null, "a harness with no runs has no last run");
});

test("a replay frame draws only what the events so far left, and skipped only at the end", () => {
  assert.deepEqual(frame(last, 0), { states: {}, current: [] });
  const two = frame(last, 2);
  assert.deepEqual(two.states, { "step:work": "ran" });
  assert.deepEqual(two.current, ["step:work"]);
  const end = frame(last, last.steps.length);
  assert.equal(end.states["gate:c5"], "skipped");
  assert.equal(end.states["gate:c4"], "ran");
  assert.deepEqual(end.states, last.states, "the end is the run's own final states");
  assert.equal(frame(last, last.steps.length - 1).states["gate:c5"], undefined);
});

test("a closed group takes its members' states, blocked first", () => {
  const dg = diagram(graph, new Set(graph.groups.map((g) => g.id)));
  const gates = dg.nodes.find((d) => d.kind === "group" && d.of === "gate" && d.group?.members.includes("gate:c1"));
  assert.ok(gates, "the measured gates close into one box");
  assert.equal(boxStates(dg, { "gate:c1": "ran" })[gates.id], "ran");
  assert.equal(boxStates(dg, { "gate:c1": "ran", "gate:c2": "blocked" })[gates.id], "blocked");
  assert.equal(boxStates(dg, { "gate:c1": "skipped" })[gates.id], "skipped");
  assert.equal(boxStates(dg, {})[gates.id], "idle");
  assert.ok(boxesOf(dg, ["gate:c2"]).has(gates.id));
});

test("the run's edges and the pulse follow the states, into where the replay is", () => {
  const dg = diagram(graph, startCollapsed(graph));
  const fr = frame(last, 3);
  const boxes = boxStates(dg, fr.states);
  const ran = dg.edges.filter((e) => edgeRan(e, boxes)).map((e) => e.id);
  assert.ok(ran.includes("step:work>step:self-check"), ran.join());
  const pulse = pulseEdges(dg, boxes, boxesOf(dg, fr.current)).map((e) => e.id);
  assert.ok(pulse.includes("step:work>step:self-check"), pulse.join());
  assert.ok(pulse.every((id) => !id.startsWith("need:")), "never from a node that didn't run");
});

test("the words: each step's result, the run's sentence, the replay's place", () => {
  assert.equal(resultWord(last.steps[2]), "Passed");
  assert.match(resultWord(last.steps[0]), /^Ran \d\d:\d\d$/);
  assert.equal(summary(last, titleOf), "Every gate passed. One branch was skipped.");
  const older = sampleHarnessLastRun("research.finding", view.runs[1].run).run!;
  assert.equal(resultWord(older.steps[1]), "Blocked");
  assert.equal(summary(older, titleOf), `Stopped at “${titleOf("step:work")}”.`);
  assert.match(stepWords(last, 3), /^STEP 3 OF 7 \/\/ \d\d:\d\d:\d\d$/);
  assert.match(stepWords(older, older.steps.length), /^STOPPED AT STEP 2 OF 2 /);
});
