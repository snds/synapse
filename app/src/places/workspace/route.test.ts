import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Workspace keeps its view and what is chosen in the address", () => {
  assert.equal(PATH, "/workspace");
  assert.equal(validateSearch({}).tab, undefined, "Structure is the address with no tab");
  assert.equal(validateSearch({ tab: "summaries" }).tab, "summaries");
  assert.equal(validateSearch({ tab: "projects", project: "07-projects/26-synapse" }).project, "07-projects/26-synapse");
  assert.equal(validateSearch({ tab: "nope" }).tab, undefined);
  const item = validateSearch({ kind: "skill", item: "03-skills/figma-use", from: "workspace" });
  assert.deepEqual([item.kind, item.item, item.from], ["skill", "03-skills/figma-use", "workspace"]);
  assert.equal(validateSearch({ summaries: "03-skills", entry: "session-end" }).entry, "session-end");
  assert.equal(validateSearch({ item: 3 }).item, undefined);
});
