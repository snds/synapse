// The growth loop's words (L7.1, SY-52). Run with `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { byId, loopFacts, loopStatus, shortDay } from "./growth.ts";

test("a trial says its day and when it ends", () => {
  const item = { id: "a", title: "Split big batons", stage: "trial" as const, day: 9, of: 14, ends: "2026-11-22" };
  assert.equal(loopStatus(item), "Day 9 of 14");
  assert.deepEqual(loopFacts(item), ["ends 22 Nov"]);
});

test("a waiting proposal keeps its own status; an archived one says its verdict", () => {
  assert.equal(loopStatus({ id: "a", title: "t", stage: "review" }), undefined);
  assert.equal(loopStatus({ id: "a", title: "t", stage: "archived", outcome: "dead" }), "Never used");
  assert.equal(loopStatus(undefined), undefined);
});

test("a follow-up names its step", () => {
  assert.deepEqual(loopFacts({ id: "a", title: "t", stage: "review", step: "archive", follows: "c1" }), ["Archive what it replaced"]);
  assert.equal(byId([{ id: "a", title: "t", stage: "review" }]).get("a")?.title, "t");
  assert.equal(shortDay("2026-01-05"), "5 Jan");
});
