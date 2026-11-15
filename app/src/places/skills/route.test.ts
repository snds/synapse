import assert from "node:assert/strict";
import { test } from "node:test";
import { PAGE_PATH, PATH, validatePageSearch, validateSearch } from "./route.ts";

test("Skills keeps the skill open, and a skill's page its path", () => {
  assert.equal(PATH, "/skills");
  assert.equal(PAGE_PATH, "/skill");
  assert.equal(validateSearch({ skill: "03-skills/uid-color-for-ui/SKILL.md" }).skill, "03-skills/uid-color-for-ui/SKILL.md");
  assert.equal(validateSearch({ skill: 3 }).skill, undefined);
  assert.equal(validatePageSearch({ path: "03-skills/design-foundations/SKILL.md" }).path, "03-skills/design-foundations/SKILL.md");
  assert.equal(validatePageSearch({}).path, undefined);
});

test("a skill's document can be in focus, with a peek over it", () => {
  assert.deepEqual(validatePageSearch({ path: "a/SKILL.md", focus: "1", peek: "loadset:dark mode" }), { path: "a/SKILL.md", focus: true, peek: "loadset:dark mode" });
  assert.equal(validateSearch({ peek: "check:a" }).peek, "check:a");
});

test("Skills' chip is in the address; an unknown one reads as All", () => {
  assert.equal(validateSearch({ show: "hub" }).show, "hub");
  assert.equal(validateSearch({ show: "failing" }).show, "failing");
  assert.equal(validateSearch({ show: "nope" }).show, undefined);
});
