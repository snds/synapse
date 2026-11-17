// Findings and the weekly digest (L7.2): the rules the two screens follow. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Finding } from "../../../generated/Finding.ts";
import {
  actionOf, areaWord, byArea, changedOf, checksOf, digestId, headline, isSafe, metaOf, quietWords, scheduleWords, trendWords, unlisted, weekWords, whenWords,
} from "./model.ts";

const finding = (over: Partial<Finding>): Finding => ({
  key: "links.resolve:a.md", check: "links.resolve", area: "workspace", live: true, severity: "high",
  summary: "A link goes nowhere", fix: "Repoint it", fix_kind: "edit", nodes: ["a.md"], count: 1,
  rule: null, ask: false, since: "2026-11-16T07:00:00+01:00", alerted: true, ...over,
});

test("a row says its area and where, with how many more files", () => {
  assert.equal(metaOf(finding({})), "Workspace // a.md");
  assert.equal(metaOf(finding({ area: "projects", nodes: ["07-projects/26-synapse", "07-projects/29-unicron"], count: 7 })), "Projects // 07-projects/26-synapse and 6 more");
  assert.equal(areaWord("coordination"), "Coordination");
  assert.equal(areaWord("elsewhere"), "Elsewhere");
});

test("the digest's findings group by area in the screens' order", () => {
  const groups = byArea([finding({ area: "projects", key: "1" }), finding({ area: "workspace", key: "2" }), finding({ area: "projects", key: "3" })]);
  assert.deepEqual(groups.map((g) => [g.area, g.findings.length]), [["workspace", 1], ["projects", 2]]);
});

test("only a mechanical fix the app knows is safe: ticked at first, and fixed in place", () => {
  const mech = finding({ check: "skills.quote", fix_kind: "mechanical" });
  assert.equal(isSafe(mech, ["skills.quote"]), true);
  assert.equal(isSafe(mech, []), false);
  assert.equal(isSafe(finding({ check: "skills.quote" }), ["skills.quote"]), false, "an edit is never safe");
  assert.equal(actionOf(mech, ["skills.quote"]).kind, "draft");
  assert.equal(actionOf(finding({}), ["skills.quote"]).label, "Open");
  assert.deepEqual(checksOf([mech, mech, finding({})]), ["skills.quote", "links.resolve"]);
});

test("the trend compares with the last digest, and says nothing before there is one", () => {
  assert.equal(trendWords(6, 11), "−5 since the last digest");
  assert.equal(trendWords(8, 6), "+2 since the last digest");
  assert.equal(trendWords(6, 6), "Same as the last digest");
  assert.equal(trendWords(6, null), undefined);
});

test("a week reads as its days, across a month too, and its address is the day it began", () => {
  assert.equal(weekWords("2026-11-09T07:00:00", "2026-11-16T07:00:00"), "9–15 Nov");
  assert.equal(weekWords("2026-10-26T07:00:00", "2026-11-02T07:00:00"), "26 Oct–1 Nov");
  assert.equal(weekWords("nonsense", "2026-11-02T07:00:00+01:00"), "");
  assert.equal(digestId({ from: "2026-11-09T07:00:00+01:00" }), "2026-11-09");
});

test("the headline says how the week went in one plain sentence", () => {
  assert.equal(
    headline({ open: 6, open_before: 11, new_count: 2, cleared_count: 7, live: 2 }),
    "A quieter week. Findings fell from 11 to 6. 2 new findings, 7 cleared. 2 findings reached you live.",
  );
  assert.equal(
    headline({ open: 3, open_before: null, new_count: 0, cleared_count: 0, live: 0 }),
    "3 findings open. Nothing new was found and nothing was cleared. None needed you at once.",
  );
  assert.match(headline({ open: 9, open_before: 6, new_count: 1, cleared_count: 0, live: 1 }), /^A busier week\. Findings rose from 6 to 9\. 1 new finding, 0 cleared\. 1 finding reached you live\.$/);
});

test("what changed lists the new, then the cleared, and counts what it leaves out", () => {
  const d = { new: [finding({ key: "n" })], cleared: [finding({ key: "c", area: "projects", check: "batons.size", summary: "A baton is over 12 KB" })], new_count: 3, cleared_count: 1 };
  const rows = changedOf(d);
  assert.deepEqual(rows.map((r) => [r.status, r.title, r.meta]), [
    ["New", "A link goes nowhere", "Workspace // links.resolve"],
    ["Cleared", "A baton is over 12 KB", "Projects // batons.size"],
  ]);
  assert.equal(unlisted(d), 2);
});

test("times read against today, and the schedule says the last check and the next digest", () => {
  const now = new Date(2026, 10, 16, 9, 0);
  assert.equal(whenWords(new Date(2026, 10, 16, 7, 0).toISOString(), now), "07:00 today");
  assert.equal(whenWords(new Date(2026, 10, 15, 7, 0).toISOString(), now), "07:00 yesterday");
  assert.equal(whenWords(new Date(2026, 10, 23, 7, 0).toISOString(), now), "Monday 07:00");
  assert.equal(
    scheduleWords({ last_lint: new Date(2026, 10, 16, 7, 0).toISOString(), next_lint: "", next_digest: new Date(2026, 10, 23, 7, 0).toISOString() }, now),
    "Last check 07:00 today. Next digest Monday 07:00.",
  );
  assert.equal(
    scheduleWords({ last_lint: null, next_lint: new Date(2026, 10, 17, 7, 0).toISOString(), next_digest: new Date(2026, 10, 23, 7, 0).toISOString() }, now),
    "First check 07:00 tomorrow. Next digest Monday 07:00.",
  );
});

test("the quiet areas are named in one sentence", () => {
  assert.equal(quietWords(["harnesses", "coordination", "devices"]), "Harnesses, Coordination and Devices: nothing found.");
  assert.equal(quietWords(["devices"]), "Devices: nothing found.");
  assert.equal(quietWords([]), undefined);
});
