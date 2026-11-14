import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Personas is a place, with the persona open", () => {
  assert.equal(PATH, "/personas");
  assert.equal(validateSearch({ persona: "acme" }).persona, "acme");
  assert.equal(validateSearch({ persona: 7 }).persona, undefined);
  assert.equal(validateSearch({}).persona, undefined);
});
