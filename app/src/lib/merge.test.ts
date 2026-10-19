// Import into this workspace (Stage 3 item 11): what needs a look comes first, your choices
// change what's written, and what stays behind is grouped by why. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { groups, leaveReasons, writes, type MergeItem } from "./merge.ts";

const it = (from: string, action: MergeItem["action"], over: Partial<MergeItem> = {}): MergeItem => ({
  from, to: `x/${from}`, node_type: "note", action, choices: [], reason: "r", inbox: false, ...over,
});

test("near-duplicates and clashes come first", () => {
  const g = groups([it("a", "add"), it("b", "union"), it("c", "add", { inbox: true }), it("d", "skip-identical"), it("e", "leave"), it("f", "held"), it("g", "keep-yours")]);
  assert.deepEqual(g.clashes.map((i) => i.from), ["b", "g"]);
  assert.deepEqual(g.inbox.map((i) => i.from), ["c"]);
  assert.deepEqual([g.adds.length, g.identical.length, g.held.length, g.leave.length], [1, 1, 1, 1]);
});

test("your choices change what's written", () => {
  const items = [it("a", "add"), it("b", "keep-yours"), it("c", "union"), it("d", "skip-identical")];
  assert.equal(writes(items, {}), 2);
  assert.equal(writes(items, { a: "leave", b: "keep-both" }), 2);
  assert.equal(writes(items, { b: "replace", c: "keep-yours" }), 2);
});

test("what stays behind is grouped by why, most first", () => {
  const r = leaveReasons([it("a", "leave", { reason: "tools" }), it("b", "leave", { reason: "adapters" }), it("c", "leave", { reason: "tools" })]);
  assert.deepEqual(r, [["tools", 2], ["adapters", 1]]);
});
