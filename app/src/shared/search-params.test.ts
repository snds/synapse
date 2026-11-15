// What every place's address shares. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { carried, flag, formatPeek, layers, oneOf, parsePeek, peekParam, str, text } from "./search-params.ts";

test("a peek reads as a lowercase kind and an id", () => {
  assert.deepEqual(parsePeek("check:links.resolve"), { kind: "check", id: "links.resolve" });
  // The id keeps its own colons and slashes: only the first colon divides.
  assert.deepEqual(parsePeek("check:links.resolve:06-context/memory/a.md"), { kind: "check", id: "links.resolve:06-context/memory/a.md" });
  // A lane adds kinds without touching the parser.
  assert.deepEqual(parsePeek("load-set:dark mode palette"), { kind: "load-set", id: "dark mode palette" });
  assert.deepEqual(parsePeek("fixrun:fix-2"), { kind: "fixrun", id: "fix-2" });
  assert.deepEqual(parsePeek("v2:x"), { kind: "v2", id: "x" });
});

test("what isn't a peek is refused", () => {
  for (const bad of ["", "check", "check:", ":id", "Check:id", "2fa:id", "a b:id", "-x:id", "über:id", 3, true, null, undefined, { kind: "check" }]) {
    assert.equal(parsePeek(bad), null, JSON.stringify(bad));
    assert.equal(peekParam(bad), undefined);
  }
});

test("a peek written is a peek read", () => {
  assert.equal(formatPeek("run", "run-c517"), "run:run-c517");
  assert.deepEqual(parsePeek(formatPeek("file", "03-skills/a/SKILL.md")), { kind: "file", id: "03-skills/a/SKILL.md" });
  assert.throws(() => formatPeek("Run", "x"), /lowercase/);
  assert.throws(() => formatPeek("run", ""), /id/);
});

test("the layers every place can show: a peek and focus", () => {
  assert.deepEqual(layers({ peek: "check:a", focus: "1" }), { peek: "check:a", focus: true });
  assert.deepEqual(layers({ peek: "nonsense", focus: 0 }), { peek: undefined, focus: undefined });
  assert.deepEqual(layers({}), { peek: undefined, focus: undefined });
});

test("a switch is on or absent, never off", () => {
  for (const on of [true, "true", 1, "1"]) assert.equal(flag(on), true);
  for (const off of [false, "false", 0, "0", "", "yes", null, undefined]) assert.equal(flag(off), undefined);
});

test("text parameters come back as written", () => {
  assert.equal(str("a"), "a");
  assert.equal(str(4), undefined);
  // The router reads `q=42` as a number and `q=true` as a yes; a search is still its words.
  assert.equal(text(42), "42");
  assert.equal(text(true), "true");
  assert.equal(text("palette"), "palette");
  assert.equal(text(null), undefined);
  assert.equal(text({}), undefined);
});

test("one of a fixed set of words, or nothing", () => {
  const VIEWS = ["list", "folders"] as const;
  assert.equal(oneOf("folders", VIEWS), "folders");
  assert.equal(oneOf("graph", VIEWS), undefined);
  assert.equal(oneOf(undefined, VIEWS), undefined);
  assert.equal(oneOf("toString", VIEWS), undefined);
});

test("what a moved address carries leaves out what wasn't there", () => {
  assert.deepEqual(carried({ app: "claude-code", none: undefined, empty: "" }), { app: "claude-code" });
  assert.deepEqual(carried({}), {});
});
