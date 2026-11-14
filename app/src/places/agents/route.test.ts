import assert from "node:assert/strict";
import { test } from "node:test";
import { OLD_PATH, PATH, moved, validateSearch } from "./route.ts";

test("Agents is a place, with the app open", () => {
  assert.equal(PATH, "/agents");
  assert.equal(validateSearch({ app: "claude-code" }).app, "claude-code");
  assert.equal(validateSearch({}).app, undefined);
});

test("/apps goes to /agents and carries its app", () => {
  assert.equal(OLD_PATH, "/apps");
  assert.deepEqual(moved({ app: "claude-code" }), { to: "/agents", search: { app: "claude-code" } });
  assert.deepEqual(moved({}), { to: "/agents", search: {} });
  assert.deepEqual(moved({ app: 3, section: "apps" }), { to: "/agents", search: {} });
});
