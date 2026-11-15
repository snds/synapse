import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Overview is the root address, with nothing selected", () => {
  assert.equal(PATH, "/");
  assert.deepEqual(validateSearch({ project: "x", issue: "y" }), { peek: undefined, focus: undefined });
});

test("Overview can show a peek over itself", () => {
  assert.equal(validateSearch({ peek: "check:links.resolve:a.md" }).peek, "check:links.resolve:a.md");
  assert.equal(validateSearch({ peek: "nonsense" }).peek, undefined);
});
