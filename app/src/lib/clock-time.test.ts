// Times in rows (cross-app settlement: clock time, the age in a tooltip). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ageWords, rowTime, toMs } from "./clock-time.ts";

// Thursday 12 November 2026, 14:26 on this machine's clock.
const now = new Date(2026, 10, 12, 14, 26).getTime();
const at = (d: number, h: number, m = 0, month = 10, year = 2026) => new Date(year, month, d, h, m).getTime();

test("a row's time: the clock today, the weekday this week, the date before", () => {
  assert.equal(rowTime(at(12, 9, 2), now), "09:02");
  assert.equal(rowTime(at(12, 0, 0), now), "00:00");
  assert.equal(rowTime(at(11, 18, 40), now), "Wed 18:40");
  assert.equal(rowTime(at(6, 8, 5), now), "Fri 08:05");
  assert.equal(rowTime(at(5, 8, 5), now), "Nov 5");
  assert.equal(rowTime(at(3, 8, 0, 0, 2025), now), "Jan 3, 2025");
  // ISO strings and dates alone read the same way.
  assert.equal(rowTime(new Date(at(11, 18, 40)).toISOString(), now), "Wed 18:40");
  assert.equal(rowTime("2026-10-01", now), "Oct 1");
  // Nothing, or something that isn't a time, stays as it was.
  assert.equal(rowTime(undefined, now), "");
  assert.equal(rowTime("soon", now), "soon");
});

test("the tooltip says how long ago", () => {
  assert.equal(ageWords(now - 20_000, now), "Just now");
  assert.equal(ageWords(now - 60_000, now), "1 minute ago");
  assert.equal(ageWords(at(12, 9, 2), now), "5 hours ago");
  assert.equal(ageWords(at(11, 18, 40), now), "Yesterday");
  assert.equal(ageWords(at(9, 8), now), "3 days ago");
  assert.equal(ageWords(at(20, 8, 0, 9), now), "3 weeks ago");
  assert.equal(ageWords(at(3, 8, 0, 0, 2025), now), "1 year ago");
  assert.equal(ageWords(null, now), "");
  assert.equal(toMs("not a date"), null);
});
