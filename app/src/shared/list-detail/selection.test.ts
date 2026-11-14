// Selection, peek and focus in the address (Y-03; D107). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { formatPeek, parsePeek } from "../search-params.ts";
import { choosesFirst, nextPeekTrail, peekBehind, withFocus, withPeek, withSelection } from "./selection.ts";

test("selecting writes the item into the address and keeps the rest", () => {
  assert.deepEqual(withSelection({ tab: "fixes" }, "fix", "001"), { tab: "fixes", fix: "001" });
  assert.deepEqual(withSelection({ severity: "high", issue: "a" }, "issue", "b"), { severity: "high", issue: "b" });
});

test("clearing takes the parameter out, never leaves it empty", () => {
  assert.deepEqual(withSelection({ issue: "a", severity: "high" }, "issue", undefined), { severity: "high" });
  assert.deepEqual(withSelection({ issue: "a" }, "issue", ""), {});
});

test("what belonged to the old selection goes with it, and stays when the selection does", () => {
  assert.deepEqual(withSelection({ check: "a", issue: "a:1" }, "check", "b", ["issue"]), { check: "b" });
  assert.deepEqual(withSelection({ check: "a", issue: "a:1" }, "check", "a", ["issue"]), { check: "a", issue: "a:1" });
  assert.deepEqual(withSelection({ check: "a", issue: "a:1" }, "check", undefined, ["issue"]), {});
});

test("a peek lies over the address: everything under it stays", () => {
  const open = withPeek({ project: "p", item: "next-action" }, { kind: "check", id: "links.resolve:a.md" });
  assert.deepEqual(open, { project: "p", item: "next-action", peek: "check:links.resolve:a.md" });
  assert.deepEqual(parsePeek(open.peek), { kind: "check", id: "links.resolve:a.md" });
  assert.deepEqual(withPeek(open, null), { project: "p", item: "next-action" });
});

test("a peek's id may hold colons, slashes and spaces; its kind is one lowercase word", () => {
  for (const id of ["a:b:c", "07-projects/18 x/SPEC.md", "run-c517c0ba11a5a24b"]) assert.deepEqual(parsePeek(formatPeek("file", id)), { kind: "file", id });
  for (const bad of ["check", ":x", "Check:x", "check:", 4, undefined, "two words:x"]) assert.equal(parsePeek(bad), null, String(bad));
  assert.throws(() => withPeek({}, { kind: "Check", id: "x" }));
});

test("focus is on or absent", () => {
  assert.deepEqual(withFocus({ file: "a.md" }, true), { file: "a.md", focus: true });
  assert.deepEqual(withFocus({ file: "a.md", focus: 1 }, false), { file: "a.md" });
  assert.deepEqual(withFocus({ file: "a.md", focus: true }, false), { file: "a.md" });
});

test("a peek opened from another has a way back; one opened from the page has none", () => {
  let trail = nextPeekTrail([], "check:a");
  assert.equal(peekBehind(trail), null);
  trail = nextPeekTrail(trail, "file:a.md");
  assert.equal(peekBehind(trail), "check:a");
  // Back: the peek before is on show again, and the trail is one shorter.
  trail = nextPeekTrail(trail, "check:a");
  assert.deepEqual(trail, ["check:a"]);
  // The same peek again changes nothing; closing clears the trail.
  assert.deepEqual(nextPeekTrail(trail, "check:a"), ["check:a"]);
  assert.deepEqual(nextPeekTrail(trail, undefined), []);
  assert.deepEqual(nextPeekTrail(trail, "nonsense"), []);
});

test("the first row is chosen by itself only where the list puts what needs you first", () => {
  const base = { needsFirst: true, split: true, selected: undefined, first: "a" };
  assert.equal(choosesFirst(base), "a");
  assert.equal(choosesFirst({ ...base, needsFirst: false }), undefined);
  assert.equal(choosesFirst({ ...base, split: false }), undefined, "a pushed detail would cover the list");
  assert.equal(choosesFirst({ ...base, selected: "b" }), undefined);
  assert.equal(choosesFirst({ ...base, first: undefined }), undefined);
});
