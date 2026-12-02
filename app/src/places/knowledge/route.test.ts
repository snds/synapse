import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Knowledge keeps the Library's address, its file and the item a link lands on", () => {
  assert.equal(PATH, "/library");
  assert.deepEqual(validateSearch({ file: "03-skills/uid-color-for-ui/SKILL.md", item: "contrast" }), {
    file: "03-skills/uid-color-for-ui/SKILL.md", item: "contrast", view: undefined, folder: undefined, peek: undefined, focus: undefined,
  });
});

test("the views are the list, the folders and memory; anything else is the default", () => {
  assert.equal(validateSearch({ view: "list" }).view, "list");
  assert.equal(validateSearch({ view: "folders" }).view, "folders");
  assert.equal(validateSearch({ view: "memory" }).view, "memory");
  // The graph is a view of Knowledge with its own address, not a value here.
  assert.equal(validateSearch({ view: "graph" }).view, undefined);
});

test("a note can be in focus", () => {
  assert.equal(validateSearch({ file: "a.md", focus: true }).focus, true);
  assert.equal(validateSearch({ file: "a.md", focus: "no" }).focus, undefined);
});

test("the Folders view keeps the folder it shows", () => {
  assert.equal(validateSearch({ view: "folders", folder: "08-knowledge/typography" }).folder, "08-knowledge/typography");
  assert.equal(validateSearch({ folder: 3 }).folder, undefined);
});
