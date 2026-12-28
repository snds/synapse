// Checks' list rules (Y-07). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Issue } from "../../generated/Issue.ts";
import { isBulk } from "../../lib/remedy.ts";
import { actionWords, canDecide, chipCounts, filesOf, findRow, headerAction, metaLine, parseKey, phoneWord, rowAction, sectionsOf, shownBy, count3 } from "./model.ts";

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

test("a group's action: Review, Draft n at once, Fix n across checks or Draft n for one, none for a decision", () => {
  const s = sectionsOf(sample(), hints);
  const by = Object.fromEntries(s.map((x) => [x.remedy, x]));
  assert.deepEqual(headerAction(by.automatic), { kind: "draft", n: 1, checks: ["frontmatter.portable"] });
  assert.deepEqual(headerAction(by.agent), { kind: "agent", verb: "Fix", n: 3, checks: ["skills.description-length", "facts.markers"] });
  assert.equal(actionWords(headerAction(by.agent)!), "Fix 3");
  assert.equal(headerAction(by.decision), null);
  assert.equal(headerAction(by.upkeep), null);
  assert.equal(headerAction(by.migration), null);
  // One check in the agent group: it is drafted, not fixed in bulk.
  const one = sectionsOf([issue("facts.markers", "edit"), issue("facts.markers", "edit")], hints)[0];
  assert.deepEqual(headerAction(one), { kind: "agent", verb: "Draft", n: 2, checks: ["facts.markers"] });
  assert.equal(actionWords(headerAction(one)!), "Draft 2");
  // A file in a waiting proposal: its group reviews.
  const waiting = sectionsOf([issue("facts.markers", "edit", { nodes: ["w.md"] })], hints, { waiting: new Set(["w.md"]) })[0];
  assert.deepEqual(headerAction(waiting), { kind: "review" });
  assert.equal(actionWords({ kind: "review" }), "Review");
});

test("a row's action is for its check alone, so an agent always drafts it", () => {
  const s = sectionsOf(sample(), hints);
  const agent = s.find((x) => x.remedy === "agent")!;
  assert.deepEqual(rowAction(agent.rows[0]), { kind: "agent", verb: "Draft", n: 2, checks: ["skills.description-length"] });
  assert.equal(rowAction(s.find((x) => x.remedy === "decision")!.rows[0]), null);
  assert.equal(rowAction(s.find((x) => x.remedy === "upkeep")!.rows[0]), null);
});

test("the chips: failing is yours, upkeep and the migration are apart, and each counts its rows", () => {
  const s = sectionsOf(sample(), hints);
  assert.deepEqual(chipCounts(s), { failing: 4, upkeep: 1, migration: 1 });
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

test("a row's words: the first file and how many more, else the check; counts as written", () => {
  const g = sectionsOf(sample(), hints).find((x) => x.remedy === "agent")!.rows[0].group;
  const { paths } = filesOf(g);
  assert.equal(metaLine({ ...g, issues: [g.issues[0]], files: 1 }), g.issues[0].nodes[0] ?? g.check);
  assert.equal(metaLine({ ...g, issues: [{ ...g.issues[0], nodes: [paths[0]] }], files: 52 }), `${paths[0]} and 51 more`);
  assert.equal(metaLine({ ...g, issues: [{ ...g.issues[0], nodes: [] }], files: 0 }), "skills.description-length");
  assert.equal(count3(7), "7");
  assert.equal(count3(146), "146");
  assert.equal(count3(1204), "1,204");
});

test("the phone's primary says its word: Review, Draft, Fix, Copy prompt", () => {
  assert.deepEqual(["waiting", "automatic", "agent", "decision", "upkeep", "migration"].map((r) => phoneWord(r as never)), ["Review", "Draft", "Fix", "Copy prompt", null, null]);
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
