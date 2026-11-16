// The list states (the briefs' 4.0; cross-app decisions 9). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { emptyOverline, errorWords, failedOverline, listState } from "./state.ts";

const read = (over: Partial<Parameters<typeof listState>[0]>) => ({ pending: false, failed: false, held: true, empty: false, ...over });

test("before the first answer the list is loading", () => {
  assert.equal(listState(read({ pending: true, held: false })), "loading");
});

test("a read again over a held answer keeps the list, not the skeleton", () => {
  assert.equal(listState(read({ pending: true, held: true })), "list");
});

test("an answer with nothing in it is empty", () => {
  assert.equal(listState(read({ empty: true })), "empty");
});

test("a failed read with nothing held shows the critical empty state", () => {
  assert.equal(listState(read({ failed: true, held: false })), "failed");
});

test("a failed read keeps the last good list under its banner", () => {
  assert.equal(listState(read({ failed: true, held: true })), "failed-kept");
  // Even when the list it keeps is empty: the person still needs to know the read failed.
  assert.equal(listState(read({ failed: true, held: true, empty: true })), "failed-kept");
});

test("an empty list's overline is the name and 00; a failed one says it wasn't read", () => {
  assert.equal(emptyOverline("Checks"), "Checks // 000");
  assert.equal(failedOverline("Checks"), "Checks // Not read");
});

test("a failure is said in the service's words", () => {
  assert.equal(errorWords(new Error("overview: no answer")), "overview: no answer");
  assert.equal(errorWords("plain"), "plain");
  assert.equal(errorWords(undefined), "");
});
