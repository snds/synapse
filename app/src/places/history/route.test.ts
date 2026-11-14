import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("History keeps the override open", () => {
  assert.equal(PATH, "/history");
  assert.equal(validateSearch({ override: "ovr-20261029-1a2b3c" }).override, "ovr-20261029-1a2b3c");
});

test("kind narrows the list to overrides, runs or checks", () => {
  for (const kind of ["overrides", "runs", "checks"]) assert.equal(validateSearch({ kind }).kind, kind);
  for (const kind of ["all", "override", "tools", undefined, 2]) assert.equal(validateSearch({ kind }).kind, undefined, String(kind));
});
