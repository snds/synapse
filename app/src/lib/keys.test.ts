// Keyboard labels per system (mercury-flows rec 21). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { isApple, keys, mod } from "./keys.ts";

test("Apple systems are told apart from the rest", () => {
  assert.equal(isApple("MacIntel"), true);
  assert.equal(isApple("macOS"), true);
  assert.equal(isApple("iPad"), true);
  assert.equal(isApple("Win32"), false);
  assert.equal(isApple("Windows"), false);
  assert.equal(isApple("Linux x86_64"), false);
});

test("a shortcut keeps its symbols on Apple and is spelled out elsewhere", () => {
  assert.equal(keys("⌘K", true), "⌘K");
  assert.equal(keys("⌘K", false), "Ctrl+K");
  assert.equal(keys("⌘⇧C", false), "Ctrl+Shift+C");
  assert.equal(keys("⌘\\", false), "Ctrl+\\");
  assert.equal(keys("⌘,", false), "Ctrl+,");
  assert.equal(keys("⌘↵", false), "Ctrl+Enter");
  assert.equal(keys("E", false), "E");
});

test("the modifier alone reads the same way", () => {
  assert.equal(mod(true), "⌘");
  assert.equal(mod(false), "Ctrl");
});
