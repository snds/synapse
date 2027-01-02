// The one review pattern's rules (Y-09). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  asState, byHarness, byReviewOrder, fixesOf, harnessChangesOf, changedSinceDraft, chipOf, diffStats, overlineParts, replacementOf, reviewRow, rowMeta, serviceWords, splitDiff, statsWords, STATUS_WORD,
} from "./model.ts";

test("each proposal state has its status word and its action row", () => {
  assert.deepEqual(STATUS_WORD, { proposed: "Review", applied: "Applied", undone: "Undone", dismissed: "Rejected", superseded: "Replaced" });
  assert.deepEqual(reviewRow("proposed"), { primary: "approve", secondary: ["reject"] }, "a waiting change: Approve, then Reject");
  assert.deepEqual(reviewRow("applied"), { primary: null, secondary: ["undo"] }, "an applied change: one secondary Undo");
  for (const s of ["undone", "dismissed", "superseded"] as const) assert.deepEqual(reviewRow(s), { primary: null, secondary: [] }, `${s}: nothing to decide`);
});

test("an unknown state reads as waiting, never as a decision", () => {
  assert.equal(asState("proposed"), "proposed");
  assert.equal(asState("something-new"), "proposed");
});

test("Fixes' chips: waiting, applied, and closed for rejected, undone and replaced", () => {
  assert.equal(chipOf("proposed"), "waiting");
  assert.equal(chipOf("applied"), "applied");
  assert.equal(chipOf("undone"), "closed");
  assert.equal(chipOf("dismissed"), "closed");
  assert.equal(chipOf("superseded"), "closed");
});

test("waiting proposals come first, newest first within a state", () => {
  const p = (id: string, state: string, created: string) => ({ id, state, created });
  const order = byReviewOrder([p("a", "applied", "2026-10-02"), p("b", "proposed", "2026-10-01"), p("c", "proposed", "2026-10-03"), p("d", "dismissed", "2026-10-04")]).map((x) => x.id);
  assert.deepEqual(order, ["c", "b", "a", "d"]);
});

test("+n −n is counted from the diff's lines", () => {
  const [f] = splitDiff("--- a/x.md\n+++ b/x.md\n@@ -1,3 +1,4 @@\n a\n-b\n+B\n+C\n c\n");
  assert.deepEqual(diffStats(f.lines), { added: 2, removed: 1 });
  assert.equal(statsWords(diffStats(f.lines)), "+2 −1", "a true minus sign");
  assert.equal(statsWords({ added: 0, removed: 0 }), "+0 −0", "both marks always show");
});

test("a diff splits into its files, each with its state", () => {
  const diff = [
    "--- a/07-projects/18-generator/SPEC.md", "+++ b/07-projects/18-generator/SPEC.md", "@@ -1,4 +1,4 @@", " ---", " title: x", "-version: 0.2", '+version: "0.2"',
    "--- /dev/null", "+++ b/new.md", "@@ -0,0 +1,2 @@", "+a", "+b",
    "--- a/old.md", "+++ /dev/null", "@@ -1 +0,0 @@", "-gone",
    "diff --git a/from.md b/to.md", "similarity index 90%", "rename from from.md", "rename to to.md", "--- a/from.md", "+++ b/to.md", "@@ -1 +1 @@", "-x", "+y",
  ].join("\n");
  const files = splitDiff(diff);
  assert.deepEqual(files.map((f) => [f.path, f.state]), [
    ["07-projects/18-generator/SPEC.md", "modified"],
    ["new.md", "added"],
    ["old.md", "deleted"],
    ["to.md", "renamed"],
  ]);
  assert.equal(files[3].previousPath, "from.md");
  assert.deepEqual(diffStats(files[0].lines), { added: 1, removed: 1 }, "a context line that reads --- is not a header");
  assert.deepEqual(files[1].lines.filter((l) => l.kind === "added").map((l) => l.newNumber), [1, 2], "line numbers follow the hunk");
});

test("a removed line that starts with '-- ' stays a line", () => {
  const [f] = splitDiff("--- a/x\n+++ b/x\n@@ -1,2 +1,1 @@\n--- old rule\n keep\n");
  assert.equal(f.lines.filter((l) => l.kind === "removed").length, 1);
});

test("the file changed since the draft is told apart from other refusals", () => {
  assert.equal(changedSinceDraft("07-projects/x.md changed since the proposal was made; re-plan it"), true);
  assert.equal(changedSinceDraft("permission denied"), false);
  assert.equal(serviceWords(new Error("Error: x changed")), "x changed");
});

test("a replaced proposal names the newer one that touches its files", () => {
  const p = (id: string, state: string, created: string, files: string[]) => ({ id, state, created, files });
  const old = p("1", "superseded", "2026-10-01", ["a.md"]);
  const all = [old, p("2", "proposed", "2026-10-02", ["a.md"]), p("3", "proposed", "2026-10-03", ["b.md"])];
  assert.equal(replacementOf(old, all)?.id, "2");
  assert.equal(replacementOf(all[1], all), undefined, "only a replaced one has a replacement");
  assert.equal(replacementOf(old, [old]), undefined, "none in the list: none named");
});

test("the overline and the row's meta leave out a fact with nothing to say", () => {
  assert.deepEqual(overlineParts({ id: "1-fix", files: 3, drafted: "today", by: "Claude Code" }).map((p) => p.text), ["1-fix", "3 files", "Drafted today", "Claude Code"]);
  assert.deepEqual(overlineParts({ id: "1-fix", files: 0 }).map((p) => p.text), ["1-fix"]);
  assert.equal(overlineParts({ id: "1-fix" })[0].asWritten, true, "the id keeps its case");
  assert.equal(rowMeta({ files: 1, ago: "today" }), "1 file · today");
  assert.equal(rowMeta({ files: 12, ago: "today", by: "Claude Code" }), "12 files · today · Claude Code");
});

const all = [{ id: "1-fix" }, { id: "2-harness" }, { id: "3-fix" }];

test("a harness change is listed under Harnesses, never among the fixes", () => {
  assert.deepEqual(fixesOf(all, [{ id: "2-harness" }]).map((p) => p.id), ["1-fix", "3-fix"]);
  assert.deepEqual(harnessChangesOf(all, [{ id: "2-harness" }]).map((p) => p.id), ["2-harness"]);
});

test("before the harnesses are read, every proposal is a fix", () => {
  assert.equal(fixesOf(all, undefined).length, 3);
  assert.equal(harnessChangesOf(all, undefined).length, 0);
  const change = (id: string, harness: string) => ({ id, files: [`harnesses/${harness}.json`] });
  assert.deepEqual(byHarness([change("1", "visual-qa.literal"), change("2", "brief"), change("3", "visual-qa.literal")]).map((g) => [g.harness, g.changes.map((c) => c.id)]), [["visual-qa.literal", ["1", "3"]], ["brief", ["2"]]]);
});

test("a decision's toast names the thing, with no full stop (Synapse 23)", async () => {
  const { decidedWords } = await import("./model.ts");
  assert.equal(decidedWords("approved", "Fix 1 issue in 1 file"), "Approved: Fix 1 issue in 1 file");
  assert.equal(decidedWords("rejected", "Harness research.finding v2"), "Rejected: Harness research.finding v2");
  assert.equal(decidedWords("approved", "Tidy the index."), "Approved: Tidy the index");
});

test("a change record reads as SY-04's guess, test and window", async () => {
  const { recordRows, testWords, windowWords, contextRows } = await import("./model.ts");
  const r = { origin: "correct", class: "other", guess: "The plan names the day.", test: { type: "route", utterance: "tidy up", expect: ["base", "tidy"] }, window_days: 14 };
  assert.deepEqual(recordRows(r).map((x) => x.label), ["Guess", "Test", "Window", "Comes from"]);
  assert.equal(testWords(r.test), "“tidy up” loads base, then tidy");
  assert.equal(testWords({ type: "none" }), "No test can prove it; your verdict closes it");
  assert.equal(windowWords(r), "14 days · from when you approve", "before it is applied");
  assert.equal(windowWords({ ...r, ledger_ts: "2026-11-16T10:00:00Z" }), "14 days · verdict on 2026-11-30");
  assert.deepEqual(contextRows({ needed: false, reason: "a new file nothing points at yet", parts: [] }), [{ label: "No context needed", value: "A new file nothing points at yet" }]);
  assert.deepEqual(contextRows({ needed: true, reason: "text moves", parts: [{ title: "What points at this", items: ["a.md", "b.md"] }] }), [{ label: "What points at this", value: "a.md; b.md" }]);
});
