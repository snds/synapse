import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Projects keeps the project, the item a link lands on, and resume", () => {
  assert.equal(PATH, "/projects");
  assert.deepEqual(validateSearch({ project: "07-projects/26-app/SESSION-STATE.md", item: "test-c8" }), {
    project: "07-projects/26-app/SESSION-STATE.md", item: "test-c8", resume: undefined, tab: undefined, peek: undefined, focus: undefined,
  });
  for (const on of [true, "true", 1]) assert.equal(validateSearch({ resume: on }).resume, true);
  assert.equal(validateSearch({ resume: false }).resume, undefined);
});

test("a run held for your decision opens as a peek over the project", () => {
  assert.equal(validateSearch({ project: "p", peek: "run:run-c517c0ba11a5a24b" }).peek, "run:run-c517c0ba11a5a24b");
});

test("a project's view is Brains unless the address names Files or History", () => {
  assert.equal(validateSearch({ tab: "files" }).tab, "files");
  assert.equal(validateSearch({ tab: "history" }).tab, "history");
  assert.equal(validateSearch({ tab: "brains" }).tab, undefined);
  assert.equal(validateSearch({ tab: "nope" }).tab, undefined);
});
