import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Agents ask has an address, and the open request is part of it", () => {
  assert.equal(PATH, "/asks");
  assert.equal(validateSearch({ ask: "change:002-x" }).ask, "change:002-x");
  assert.equal(validateSearch({ ask: 4 }).ask, undefined);
});
