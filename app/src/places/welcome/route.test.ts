import assert from "node:assert/strict";
import { test } from "node:test";
import { NOWHERE_PATH, PATH, moved, validateSearch } from "./route.ts";

test("first run has its address, which goes to the Overview until it is built", () => {
  assert.equal(PATH, "/welcome");
  assert.deepEqual(moved(), { to: "/", search: {} });
  assert.deepEqual(validateSearch({ step: 2 }), {});
});

test("any other one-word address is the place that isn't there", () => {
  assert.equal(NOWHERE_PATH, "/$place");
});
