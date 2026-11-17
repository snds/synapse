import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Coordination opens on live sessions; claims, a collision, a handoff and the family tree are views", () => {
  assert.equal(PATH, "/coordination");
  assert.equal(validateSearch({}).view, undefined);
  for (const v of ["claims", "collision", "handoff", "family"]) assert.equal(validateSearch({ view: v }).view, v);
  assert.equal(validateSearch({ view: "nope" }).view, undefined);
  const c = validateSearch({ view: "collision", session: "cx-1", path: "src/main.rs" });
  assert.equal(c.session, "cx-1");
  assert.equal(c.path, "src/main.rs");
  assert.equal(validateSearch({ view: "claims", kind: "baton" }).kind, "baton");
  assert.equal(validateSearch({ view: "claims", kind: "nope" }).kind, undefined);
});
