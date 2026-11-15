import assert from "node:assert/strict";
import { test } from "node:test";
import { NOWHERE_PATH, PATH, validateSearch } from "./route.ts";

test("first run has its address, and carries nothing", () => {
  assert.equal(PATH, "/welcome");
  assert.deepEqual(validateSearch({ step: 2 }), {});
});

test("any other one-word address is the place that isn't there", () => {
  assert.equal(NOWHERE_PATH, "/$place");
});
