// The shrink order of list + detail (4.0; C8). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { columnsFor, DETAIL, DETAIL_MIN, GAP, LIST, LIST_MIN, RAIL, SIDEBAR, SPLIT_MIN } from "./widths.ts";

test("at 1440 the columns are 432 and 648, as drawn", () => {
  // 1440 less two 48 gutters, the 204 sidebar and its 24 gap: 1116.
  const c = columnsFor(1116);
  assert.deepEqual([c.step, c.list, c.detail + (1116 - LIST - GAP - c.detail)], ["full", 432, 660]);
  assert.equal(columnsFor(LIST + GAP + DETAIL).detail, DETAIL);
});

test("the detail gives way first, down to 480", () => {
  // The app's default window, 1320: 996 of content.
  assert.deepEqual(columnsFor(996), { step: "detail", list: 432, detail: 540, rail: false });
  assert.deepEqual(columnsFor(LIST + GAP + DETAIL_MIN), { step: "detail", list: 432, detail: 480, rail: false });
});

test("then the list, down to 320", () => {
  assert.deepEqual(columnsFor(900), { step: "list", list: 396, detail: 480, rail: false });
  assert.deepEqual(columnsFor(SPLIT_MIN), { step: "list", list: LIST_MIN, detail: DETAIL_MIN, rail: false });
  assert.equal(SPLIT_MIN, 824);
});

test("then the sidebar shows as its rail and hands its width over", () => {
  const c = columnsFor(SPLIT_MIN - 1);
  assert.equal(c.step, "rail");
  assert.equal(c.rail, true);
  assert.equal(c.list + GAP + c.detail, SPLIT_MIN - 1 + SIDEBAR - RAIL);
  // The 960 minimum window: 960 less two 24 gutters, the sidebar and its gap is 684.
  assert.equal(columnsFor(684).step, "rail");
});

test("then the detail is pushed, and each column is the whole content", () => {
  const content = SPLIT_MIN - (SIDEBAR - RAIL) - 1;
  assert.deepEqual(columnsFor(content), { step: "push", list: content + SIDEBAR - RAIL, detail: content + SIDEBAR - RAIL, rail: true });
  assert.equal(columnsFor(700, "rail").step, "push");
  assert.equal(columnsFor(700, "none").step, "push");
});

test("a sidebar already collapsed gives nothing more", () => {
  assert.deepEqual(columnsFor(900, "rail"), { step: "list", list: 396, detail: 480, rail: true });
  assert.equal(columnsFor(SPLIT_MIN - 1, "rail").step, "push");
});

test("the order never skips a step as the width falls", () => {
  const order = ["full", "detail", "list", "rail", "push"];
  let at = 0;
  for (let w = 1400; w >= 400; w -= 1) {
    const step = order.indexOf(columnsFor(w).step);
    assert.ok(step === at || step === at + 1, `at ${w} the step went from ${order[at]} to ${order[step]}`);
    at = step;
  }
  assert.equal(order[at], "push");
});
