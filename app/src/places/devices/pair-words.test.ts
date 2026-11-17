import assert from "node:assert/strict";
import { test } from "node:test";
import { cantWords, canWords, mmss, stepOf } from "./pair-words.ts";

const base = { id: "x", link: null, code: null, seconds_left: 0, words: null, joining: null, scope: null, device: null, refused: [] };

test("the step follows the pairing", () => {
  assert.equal(stepOf(null), 0);
  assert.equal(stepOf({ ...base, stage: "waiting" }), 0);
  assert.equal(stepOf({ ...base, stage: "words" }), 1);
  assert.equal(stepOf({ ...base, stage: "paired" }), 2);
  assert.equal(stepOf({ ...base, stage: "expired" }), 0);
});

test("a phone's key is scoped, in words", () => {
  assert.equal(canWords("phone"), "See live sessions, approve or deny");
  assert.equal(cantWords("phone"), "Read files, change the workspace, add devices");
  assert.equal(mmss(114), "01:54");
  assert.equal(mmss(0), "00:00");
});
