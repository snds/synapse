import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("the graph keeps every parameter it took", () => {
  assert.equal(PATH, "/graph");
  assert.deepEqual(validateSearch({ node: "03-skills/lead-ui-designer/SKILL.md", view: "list", flat: "true", height: "recency" }), {
    node: "03-skills/lead-ui-designer/SKILL.md", view: "list", flat: true, height: "recency", peek: undefined, focus: undefined,
  });
});

test("what it doesn't know reads as the default", () => {
  assert.deepEqual(validateSearch({ view: "map", flat: false, height: "tier" }), { node: undefined, view: undefined, flat: undefined, height: undefined, peek: undefined, focus: undefined });
  for (const on of [true, "true", 1]) assert.equal(validateSearch({ flat: on }).flat, true);
});

test("view=graph asks for the picture where the list opens first", () => {
  assert.equal(validateSearch({ view: "graph" }).view, "graph");
});
