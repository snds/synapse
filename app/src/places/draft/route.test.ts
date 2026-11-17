import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("a draft keeps its gathering, topic and kind in the address", () => {
  assert.equal(PATH, "/draft");
  const s = validateSearch({ id: "gather-20261116T110600-1", topic: "release notes", kind: "skill", peek: "proposal:901-x" });
  assert.deepEqual(s, { id: "gather-20261116T110600-1", topic: "release notes", kind: "skill", peek: "proposal:901-x", focus: undefined });
  assert.equal(validateSearch({ kind: "framework" }).kind, undefined);
  assert.equal(validateSearch({ topic: 42 }).topic, "42");
});
