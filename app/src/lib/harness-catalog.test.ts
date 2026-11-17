// The harness catalog (Stage L L4.1, SY-40): groups in their order, the filter's counts, the
// address of a row, and the row's words.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  blocksIn, controlsWords, entryKey, findEntry, fewWords, gatesWords, groupCounts, grouped, isShow, metrics, originWords, runWord, shortName, supportsWords, weekWords,
  type Catalog, type CatalogEntry,
} from "./harness-catalog.ts";

function entry(over: Partial<CatalogEntry>): CatalogEntry {
  return {
    id: "research.finding", title: "A research finding", version: 1, group: "output", domain: "research", output: "finding",
    origin: { source: "library", kind: "library", path: null }, state: "on", live: true, used: true, reviewed: true,
    controls: [], gates: [], supports: [], gaps: 0, last_run: null, surfaces: [], problem: null,
    ...over,
  };
}

const catalog: Catalog = {
  entries: [
    entry({ id: "research.finding", title: "A research finding", used: false }),
    entry({ id: "research.finding", title: "Research, ours", origin: { source: "workspace", kind: "workspace", path: "harnesses/research.finding.json" } }),
    entry({ id: "spec.review", title: "Spec review", used: false, state: "muted", live: false, origin: { source: "plugins", kind: "git-repo", path: "harnesses/spec.review.json" }, last_run: { run: "run-b", result: "blocked", blocked: "needs-person", at: "2026-11-16T18:02:00Z" } }),
    entry({ id: "qa.close-out", title: "QA close-out", group: "domain", last_run: { run: "run-c", result: "blocked", blocked: "retry-cap", at: "2026-11-15T10:00:00Z" } }),
    entry({ id: "workspace.correction", title: "Synapse's own change", group: "own" }),
  ],
  sources: 3,
  week: { runs: 38, passed: 36, failed: 0, blocked: 2 },
};

test("groups come in the drawn order, and an empty group isn't shown", () => {
  assert.deepEqual(grouped(catalog, "all", "App").map((g) => g.id), ["output", "domain", "own"]);
  assert.deepEqual(grouped(catalog, "domain", "App").map((g) => g.rows.length), [1]);
  assert.deepEqual(grouped(catalog, "role", "App"), []);
  assert.equal(grouped(catalog, "all", "App")[0].title, "Output // makes a thing");
  assert.equal(grouped(catalog, "own", "App")[0].title, "App's own", "the app's own group is named for the app");
});

test("the kind filter counts each group, and reads only its own values", () => {
  assert.deepEqual(groupCounts(catalog), { all: 5, output: 3, domain: 1, role: 0, own: 1 });
  assert.ok(isShow("own") && isShow("all"));
  assert.ok(!isShow("nonsense") && !isShow(undefined));
});

test("a row's address names its source only when the gate doesn't use that copy", () => {
  assert.deepEqual(entryKey(catalog.entries[1]), { harness: "research.finding" });
  assert.deepEqual(entryKey(catalog.entries[0]), { harness: "research.finding", from: "library" });
  assert.equal(findEntry(catalog, "research.finding")?.origin.source, "workspace", "the gate's copy first");
  assert.equal(findEntry(catalog, "research.finding", "library")?.title, "A research finding");
  assert.equal(findEntry(catalog, "spec.review")?.origin.source, "plugins", "else the only copy");
  assert.equal(findEntry(catalog, "spec.review", "elsewhere"), undefined);
  assert.equal(findEntry(catalog, undefined), undefined);
});

test("files read by short names: a skill by its folder", () => {
  assert.equal(shortName("03-skills/research-methods/SKILL.md"), "research-methods");
  assert.equal(shortName("01-frameworks/06-qa.md"), "06-qa");
  assert.equal(shortName("AGENTS.md"), "AGENTS");
  assert.equal(shortName("tools/close-out.py"), "close-out.py");
  assert.equal(fewWords(["a", "b", "c", "d", "e"]), "a, b, c +2 more");
  assert.equal(fewWords([]), "");
});

test("a row says what it loads, who decides its gates and what it relies on", () => {
  const e = entry({
    controls: ["03-skills/literature-review/SKILL.md", "03-skills/research-methods/SKILL.md"],
    gates: [
      { id: "c1", level: "must", statement: "", class: "measured", by: "research.dates", counts: true },
      { id: "c2", level: "must", statement: "", class: "measured", by: "research.cited", counts: true },
      { id: "c4", level: "must", statement: "", class: "judged", by: "a judge", counts: false },
      { id: "c5", level: "must-not", statement: "", class: "person", by: "the owner", counts: true },
    ],
    supports: [
      { kind: "reading", name: "03-skills/research-methods/SKILL.md", from: "workspace" },
      { kind: "check", name: "research.dates", from: "built in" },
      { kind: "check", name: "research.cited", from: "built in" },
    ],
  });
  assert.equal(controlsWords(e), "literature-review, research-methods");
  assert.equal(gatesWords(e), "2 checked, 1 by a judge, 1 by you");
  assert.equal(supportsWords(e), "research-methods // workspace, research.dates // built in +1 more");
  assert.equal(originWords(e), "Built in");
  assert.equal(originWords(catalog.entries[2]), "plugins");
});

test("the metrics: harnesses in their sources, gates, the week's runs, and what's blocked now", () => {
  const m = metrics(catalog);
  assert.equal(m.harnesses, 5);
  assert.equal(m.sources, 3);
  assert.equal(m.blocked, 2);
  assert.equal(m.newestBlocked?.title, "Spec review", "the newest block is named");
  assert.equal(weekWords(catalog.week), "36 passed, 2 blocked");
  assert.equal(weekWords({ runs: 0, passed: 0, failed: 0, blocked: 0 }), "None yet");
  assert.equal(runWord({ run: "r", result: "fail", blocked: null, at: "" }), "Failed");
});

test("the apps where a harness can stop an agent, by name", () => {
  const e = entry({ surfaces: [{ surface: "claude-code", label: "Claude Code", can_block: true }, { surface: "cursor", label: "Cursor", can_block: false }] });
  assert.deepEqual(blocksIn(e), ["Claude Code"]);
});
