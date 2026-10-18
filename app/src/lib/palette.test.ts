// The palette's ranking (F7). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { best, score, top } from "./palette.ts";

test("a match at the start beats a word start, which beats anywhere", () => {
  assert.equal(score("Health", "hea"), 100);
  assert.equal(score("Go to Health", "hea"), 80);
  assert.equal(score("uid-color-for-ui", "color"), 80);
  assert.equal(score("watercolor", "color"), 60);
  assert.equal(score("dark-mode palette", "palette dark"), 40);
  assert.equal(score("Domains & skills", "dmsk"), 20, "an abbreviation, letters close enough");
  assert.equal(score("Domains & skills", "dkl"), 0, "letters spread too far apart");
  assert.equal(score("lead-ui-designer", "lud"), 20);
  assert.equal(score("anything", ""), 0);
  assert.equal(score("Settings", "zzz"), 0);
});

test("other words count a little less than the label", () => {
  assert.equal(best("lock", "Lockdown", "a password manager"), 100);
  assert.equal(best("password", "Lockdown", "a password manager"), 75);
});

test("top keeps the best few, ties in order", () => {
  const items = ["Library", "Graph", "Health", "Home", "Help"];
  assert.deepEqual(top(items, "h", (s) => [s], 3).map((r) => r.item), ["Health", "Home", "Help"]);
  assert.deepEqual(top(items, "zz", (s) => [s], 3), []);
});
