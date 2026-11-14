import assert from "node:assert/strict";
import { test } from "node:test";
import { initials } from "./initials.ts";

test("initials are the first letters of the first and last words", () => {
  assert.equal(initials("Sample Person"), "SP");
  assert.equal(initials("  pat   lee  example "), "PE");
  assert.equal(initials("Pat"), "P");
  assert.equal(initials(""), "?");
  assert.equal(initials("   "), "?");
});
