// An ask's references (plan 14 §12.5): files open in place at their anchor, web pages outside.
import assert from "node:assert/strict";
import { test } from "node:test";
import { isWeb, linkWords, refLabel } from "./refs.ts";

test("workspace and repo files open in a sheet; web addresses open in the browser", () => {
  assert.equal(isWeb("docs/plan/13-session-handler.md#6-claims-and-collisions"), false);
  assert.equal(isWeb("#a-updates"), false);
  assert.equal(isWeb("checkout:docs/decisions.md#d12"), false);
  assert.equal(isWeb("https://example.com/a#b"), true);
  assert.equal(isWeb("mailto:someone@example.com"), true);
});

test("a reference reads as its file and anchor, and a question keeps only its link words", () => {
  assert.equal(refLabel("docs/plan/13-session-handler.md#6-claims-and-collisions"), "13-session-handler.md § 6-claims-and-collisions");
  assert.equal(refLabel("decisions.md"), "decisions.md");
  assert.equal(refLabel("#a-updates"), "this file § a-updates");
  assert.equal(refLabel("https://example.com/"), "example.com");
  assert.equal(linkWords("Is [the claims rule](docs/x.md#6) right?"), "Is the claims rule right?");
});
