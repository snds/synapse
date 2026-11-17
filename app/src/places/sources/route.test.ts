import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Sources: the list, a source, and the three other views by address", () => {
  assert.equal(PATH, "/sources");
  assert.deepEqual(validateSearch({}), { tab: undefined, source: undefined, show: undefined, kind: undefined, overlap: undefined, entry: undefined, inbox: undefined, connect: undefined, peek: undefined, focus: undefined });
  assert.equal(validateSearch({ tab: "sources" }).tab, undefined, "the first view is the address with no tab");
  assert.equal(validateSearch({ tab: "listener" }).tab, "listener", "the listener's notification opens the inbox");
  assert.equal(validateSearch({ tab: "nope" }).tab, undefined);
  assert.equal(validateSearch({ source: "obra-superpowers" }).source, "obra-superpowers");
  assert.equal(validateSearch({ show: "muted" }).show, "muted");
  assert.equal(validateSearch({ show: "all" }).show, undefined);
  assert.equal(validateSearch({ kind: "rule" }).kind, "rule");
  assert.equal(validateSearch({ inbox: "adopted" }).inbox, "adopted");
  assert.equal(validateSearch({ connect: "1" }).connect, true);
});
