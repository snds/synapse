import assert from "node:assert/strict";
import { test } from "node:test";
import { heldLine } from "./connections.ts";

const step = { id: "x", does: null, changed: false, network: null, safety: null, runs: [] };

test("says what a waiting step would do, in plain words", () => {
  assert.equal(heldLine(step), "New");
  assert.equal(heldLine({ ...step, changed: true, network: "trackers", safety: "writes-remote" }), "Changed · changes things online · uses Issue trackers");
  assert.equal(heldLine({ ...step, network: "somewhere", safety: "odd" }), "New · odd · uses somewhere");
});
