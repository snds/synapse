import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Harnesses keeps the harness or the run open", () => {
  assert.equal(PATH, "/harnesses");
  assert.equal(validateSearch({ harness: "visual-qa.literal" }).harness, "visual-qa.literal");
  assert.equal(validateSearch({ run: "run-c517c0ba11a5a24b" }).run, "run-c517c0ba11a5a24b");
});

test("the views: harnesses is the first, then runs, checkers and gates", () => {
  for (const tab of ["harnesses", undefined, "overview", "nonsense"]) assert.equal(validateSearch({ tab }).tab, undefined, String(tab));
  for (const tab of ["runs", "checkers", "gates"]) assert.equal(validateSearch({ tab }).tab, tab);
});

test("today's `checks` lands on checkers", () => {
  assert.equal(validateSearch({ tab: "checks" }).tab, "checkers");
});

test("a harness change under review is an address state, with its proposal", () => {
  assert.deepEqual(validateSearch({ tab: "review", proposal: "002-harness-research-finding-v2" }), {
    harness: undefined, from: undefined, run: undefined, tab: "review", proposal: "002-harness-research-finding-v2", show: undefined, view: undefined, peek: undefined, focus: undefined,
  });
});

test("the catalog keeps its kind filter and which copy of a harness is open", () => {
  assert.equal(validateSearch({ show: "role" }).show, "role");
  assert.equal(validateSearch({ show: "everything" }).show, undefined);
  assert.equal(validateSearch({ harness: "research.finding", from: "library" }).from, "library");
});

test("a harness's diagram is an address state, with its harness", () => {
  const s = validateSearch({ tab: "diagram", harness: "design-system.component-spec" });
  assert.equal(s.tab, "diagram");
  assert.equal(s.harness, "design-system.component-spec");
});

test("a diagram's last run is an address state, with the run picked", () => {
  const s = validateSearch({ tab: "diagram", harness: "research.finding", view: "last-run", run: "run-0b7a3c9de4f21865" });
  assert.equal(s.view, "last-run");
  assert.equal(s.run, "run-0b7a3c9de4f21865");
  assert.equal(validateSearch({ tab: "diagram", view: "design" }).view, undefined, "Design is the address with no view");
});

test("a harness being made or edited is an address state, with its draft", () => {
  assert.equal(validateSearch({ draft: "harness-draft-1" }).draft, "harness-draft-1");
  assert.equal("draft" in validateSearch({}), false, "no draft, no key");
});

test("a diagram's chosen node is an address state", () => {
  const s = validateSearch({ tab: "diagram", harness: "research.finding", view: "last-run", node: "gate:c1" });
  assert.equal(s.node, "gate:c1");
  assert.equal("node" in validateSearch({ tab: "diagram" }), false, "no node, no key");
});
