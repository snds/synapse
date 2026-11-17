import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, isStart, validateSearch } from "./route.ts";

test("Starting a workspace opens on the welcome, with a view and a pick in the address", () => {
  assert.equal(PATH, "/start");
  assert.deepEqual(validateSearch({}), { view: undefined, pick: undefined });
  assert.deepEqual(validateSearch({ view: "preview", pick: "designer" }), { view: "preview", pick: "designer" });
  assert.equal(validateSearch({ view: "nope" }).view, undefined);
  assert.equal(validateSearch({ pick: "../etc" }).pick, undefined);
  assert.ok(isStart("/start"));
  assert.ok(!isStart("/welcome"));
});

test("The interview and its setup have their own views; the interview's result is a pick", () => {
  assert.equal(validateSearch({ view: "interview" }).view, "interview");
  assert.equal(validateSearch({ view: "setup" }).view, "setup");
  assert.deepEqual(validateSearch({ view: "preview", pick: "interview" }), { view: "preview", pick: "interview" });
});

test("Research my public work has its own view", () => {
  assert.equal(validateSearch({ view: "research" }).view, "research");
});
