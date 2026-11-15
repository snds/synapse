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

test("run keeps a run of the merged list open", () => {
  assert.equal(validateSearch({ run: "tool:run-2" }).run, "tool:run-2");
  assert.equal(validateSearch({ run: "check:2026-10-16T18:00:00.000Z" }).run, "check:2026-10-16T18:00:00.000Z");
  assert.equal(validateSearch({}).run, undefined);
});
