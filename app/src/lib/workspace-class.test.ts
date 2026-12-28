import assert from "node:assert/strict";
import { test } from "node:test";
import { classLabel, inClass } from "./workspace-class.ts";

test("a class reads in words", () => {
  assert.equal(classLabel("personal"), "Personal");
  assert.equal(classLabel("employer"), "Employer");
  assert.equal(classLabel("family"), "Family");
  assert.equal(inClass("employer"), "in employer workspaces");
});
