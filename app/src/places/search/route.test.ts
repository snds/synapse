import assert from "node:assert/strict";
import { test } from "node:test";
import { KINDS, PATH, validateSearch } from "./route.ts";

test("Search keeps the words in the address", () => {
  assert.equal(PATH, "/search");
  assert.equal(validateSearch({ q: "palette" }).q, "palette");
  assert.equal(validateSearch({ q: "dark mode" }).q, "dark mode");
  // The router reads these as a number and a yes; they are still what was typed.
  assert.equal(validateSearch({ q: 404 }).q, "404");
  assert.equal(validateSearch({ q: true }).q, "true");
  // An empty search is the address with no words.
  assert.equal(validateSearch({ q: "" }).q, undefined);
  assert.equal(validateSearch({}).q, undefined);
});

test("kind is one of the six kinds a result can be", () => {
  assert.deepEqual([...KINDS], ["knowledge", "skills", "checks", "harnesses", "projects", "settings"]);
  for (const kind of KINDS) assert.equal(validateSearch({ q: "a", kind }).kind, kind);
  assert.equal(validateSearch({ q: "a", kind: "files" }).kind, undefined);
});
