// The severity marks (Y-07). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SEVERITIES, SEVERITY_MARK, worstOf } from "./severity-marks.ts";

test("each severity has the glyph the brief names", () => {
  assert.deepEqual(
    SEVERITIES.map((s) => [s, SEVERITY_MARK[s].icon]),
    [
      ["critical", "misuse--outline"],
      ["high", "warning--alt"],
      ["medium", "warning--diamond"],
      ["low", "information--square"],
      ["info", "information"],
    ],
  );
});

test("no two severities share a glyph, so none rests on colour", () => {
  assert.equal(new Set(SEVERITIES.map((s) => SEVERITY_MARK[s].icon)).size, SEVERITIES.length);
});

test("only critical takes the critical ink", () => {
  assert.deepEqual(SEVERITIES.filter((s) => SEVERITY_MARK[s].critical), ["critical"]);
});

test("each severity has its word, for the tooltip and the screen reader", () => {
  assert.deepEqual(SEVERITIES.map((s) => SEVERITY_MARK[s].word), ["Critical", "High", "Medium", "Low", "Info"]);
});

test("the worst of several is the most severe; none reads as info", () => {
  assert.equal(worstOf(["low", "high", "medium"]), "high");
  assert.equal(worstOf(["info", "critical"]), "critical");
  assert.equal(worstOf([]), "info");
});
