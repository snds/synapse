// Checks' list rules (Y-07). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Issue } from "../../generated/Issue.ts";
import { isBulk } from "../../lib/remedy.ts";
import { canDecide, chipCounts, filesOf, findRow, fixersOf, listOf, parseKey, rowAct, sectionsOf, shownBy, count3 } from "./model.ts";
import { dayKey, dayWords } from "./days.ts";

type I = Issue & { id: string };
let n = 0;
const issue = (check: string, fix_kind: string, extra: Partial<I> = {}): I => ({
  check, fix_kind, severity: "high", category: "c", nodes: [`${check}-${++n}.md`], count: 1, summary: "s", fix: "f", id: `${check}:${n}`, ...extra,
});
const hints = { automatic: ["frontmatter.portable"], not_for_agents: { "links.resolve": "the target is elsewhere" }, upkeep: { "batons.size": "moves by itself" } };

const sample = () => [
  issue("frontmatter.portable", "mechanical", { id: "auto-1" }),
  issue("skills.description-length", "edit", { id: "len-1" }),
  issue("skills.description-length", "edit", { id: "len-2" }),
  issue("facts.markers", "edit", { id: "mark-1" }),
  issue("links.resolve", "edit", { id: "link-1" }),
  issue("batons.size", "edit", { id: "baton-1" }),
  issue("identity.present", "mechanical", { id: "mig-1", summary: "Migration pending: 9 nodes", count: 9 }),
];

test("a bulk fix spans two or more checks; one check or any files are drafted", () => {
  assert.equal(isBulk({}), true, "every fix an agent can draft");
  assert.equal(isBulk({ checks: ["a", "b"] }), true);
  assert.equal(isBulk({ checks: ["a"] }), false);
  assert.equal(isBulk({ checks: ["a", "b"], paths: ["x.md"] }), false, "named files are always drafted for review");
});

test("one plain list: worst first, your choices ahead at the same level, then the one over more files", () => {
  const s = sectionsOf([
    issue("facts.markers", "edit", { severity: "medium" }),
    issue("frontmatter.portable", "mechanical", { severity: "medium", count: 9 }),
    issue("skills.description-length", "edit"),
    issue("links.resolve", "edit"),
    issue("coverage.should-move", "move", { severity: "medium" }),
    issue("walls.persona-content", "move", { severity: "critical", count: 56 }),
    issue("batons.size", "edit", { severity: "critical" }),
  ], hints);
  const rows = listOf(s, "failing");
  assert.deepEqual(rows.map((r) => r.group.check), ["walls.persona-content", "links.resolve", "skills.description-length", "coverage.should-move", "frontmatter.portable", "facts.markers"]);
  assert.deepEqual(rows.map((r) => rowAct(r)?.word), ["Choose", "Choose", "Fix", "Choose", "Fix", "Fix"]);
  // "Fix 3" counts rows, and says who fixes which.
  assert.deepEqual(fixersOf(rows), { total: 3, app: ["frontmatter.portable"], agent: ["skills.description-length", "facts.markers"] });
});

test("a row's one action: review what waits, bring back what was left, nothing for upkeep and the migration", () => {
  const act = (list: I[], ctx = {}, extra = {}) => rowAct(sectionsOf(list, { ...hints, ...extra }, ctx)[0].rows[0]);
  assert.deepEqual(act([issue("facts.markers", "edit", { nodes: ["w.md"] })], { waiting: new Set(["w.md"]) }), { kind: "review", word: "Review" });
  assert.deepEqual(act([issue("facts.markers", "edit", { id: "x" })], {}, { left: { x: "2027-02-01" } }), { kind: "back", word: "Bring back" });
  assert.equal(act([issue("batons.size", "edit")]), null);
  assert.equal(act([issue("identity.present", "mechanical", { summary: "Migration pending: 9 nodes" })]), null);
});

test("what was left for later is out of the list and its count; the rest of its check stays", () => {
  const s = sectionsOf(sample(), { ...hints, left: { "len-1": "2027-02-01", "link-1": "2027-02-01" } });
  assert.deepEqual(chipCounts(s), { failing: 3, upkeep: 1, migration: 1, left: 2 });
  assert.equal(listOf(s, "failing").find((r) => r.group.check === "skills.description-length")?.group.issues.length, 1);
  assert.deepEqual(listOf(s, "left").map((r) => r.key).sort(), ["links.resolve", "skills.description-length@left"]);
});

test("a day reads as a day here, whatever the time zone", () => {
  assert.equal(dayKey(new Date(2027, 0, 5, 23, 59)), "2027-01-05");
  assert.equal(dayWords("2027-01-20", new Date(2027, 0, 1)), "January 20");
  assert.equal(dayWords("2028-01-01", new Date(2027, 0, 1)), "January 1, 2028");
});

test("the chips: failing is yours, upkeep and the migration are apart, and each counts its rows", () => {
  const s = sectionsOf(sample(), hints);
  assert.deepEqual(chipCounts(s), { failing: 4, upkeep: 1, migration: 1, left: 0 });
  assert.deepEqual(shownBy(s, "failing").map((x) => x.remedy), ["automatic", "agent", "decision"]);
  assert.deepEqual(shownBy(s, "upkeep").map((x) => x.remedy), ["upkeep"]);
  assert.deepEqual(shownBy(s, "migration").map((x) => x.remedy), ["migration"]);
});

test("a link to an issue opens its check's row; a check's key opens its row", () => {
  const s = sectionsOf(sample(), hints);
  assert.equal(findRow(s, { issue: "len-2" })?.key, "skills.description-length");
  assert.equal(findRow(s, { check: "links.resolve" })?.remedy, "decision");
  assert.equal(findRow(s, { check: "links.resolve", issue: "mark-1" })?.key, "facts.markers", "the issue a link names decides");
  assert.equal(findRow(s, { issue: "gone", check: "links.resolve" })?.key, "links.resolve", "an issue that is gone falls back to the check");
  assert.equal(findRow(s, { check: "nothing.here" }), undefined);
  assert.equal(findRow(s, {}), undefined);
});

test("a check in two groups has a key for each, and an old key still lands", () => {
  const list = [issue("facts.markers", "edit", { nodes: ["w.md"], id: "w" }), issue("facts.markers", "edit", { id: "a" })];
  const s = sectionsOf(list, hints, { waiting: new Set(["w.md"]) });
  assert.deepEqual(s.flatMap((x) => x.rows.map((r) => r.key)), ["facts.markers@waiting", "facts.markers@agent"]);
  assert.equal(findRow(s, { check: "facts.markers@agent" })?.remedy, "agent");
  assert.equal(findRow(s, { check: "facts.markers" })?.remedy, "waiting", "the bare name opens the first group that holds it");
  assert.equal(findRow(s, { check: "facts.markers@decision" })?.remedy, "waiting", "a group it has left since: still its check");
  assert.deepEqual(parseKey("facts.markers@agent"), { check: "facts.markers", remedy: "agent" });
  assert.deepEqual(parseKey("user@example"), { check: "user@example" });
});

test("counts as written", () => {
  assert.deepEqual([7, 146, 1204].map(count3), ["7", "146", "1,204"]);
});

test("a check's files are listed once each, with how many more the engine counts", () => {
  const g = { check: "x", worst: "high" as const, files: 56, issues: [issue("x", "move", { nodes: ["a.md", "b.md"], count: 56 }), issue("x", "move", { nodes: ["b.md"] })] };
  assert.deepEqual(filesOf(g), { paths: ["a.md", "b.md"], more: 54 });
});

test("a decision is made here when the app can make the change; the rest go to an agent or another place", () => {
  const link = (extra: Partial<I> = {}) => issue("links.resolve", "edit", { summary: "[[x]] doesn't resolve to any file, alias or skill.", ...extra });
  assert.equal(canDecide(link()), true);
  assert.equal(canDecide(link({ severity: "info" })), false, "a link in a pinned copy");
  assert.equal(canDecide(link({ summary: "`hub: x` names no skill." })), false, "a name in the frontmatter, not a link");
  assert.equal(canDecide(issue("projects.stray", "move")), true);
  assert.equal(canDecide(issue("lifecycle.superseded", "retire")), true);
  assert.equal(canDecide(issue("lifecycle.superseded", "edit")), false);
  assert.equal(canDecide(issue("walls.persona-content", "move", { count: 56 })), false);
});
