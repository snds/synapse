// What agents ask that can wait, in one list. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { agentAsks, changeWords, ownDrafts, type Change } from "./agent-asks.ts";

const change = (id: string, over: Partial<Change> = {}): Change => ({ id, title: id, why: "", created: "2026-10-28T10:00:00Z", state: "proposed", files: ["notes/a.md"], ...over });

test("a change is an agent's only when one asked for it", () => {
  const list = [
    change("own", { why: "conformance: a file changed" }),
    change("codex", { asked: { by: "codex", title: "Allow longer quotes", why: "The limit would go to 40." } }),
    change("done", { state: "applied", asked: { by: "codex" } }),
  ];
  assert.deepEqual(agentAsks({ proposals: list }).map((a) => [a.id, a.title, a.why, a.by]), [["codex", "Allow longer quotes", "The limit would go to 40.", "codex"]]);
  assert.deepEqual(ownDrafts(list).map((c) => c.id), ["own"]);
});

test("newest first, whatever the kind", () => {
  const asks = agentAsks({
    proposals: [change("a", { asked: {}, created: "2026-10-28T10:00:00Z" })],
    setup: [
      { id: "r1", installer: "projects-pointer", why: "It drifted.", from: "codex", created: Date.parse("2026-10-28T11:00:00Z") / 1000, state: "waiting" },
      { id: "r0", installer: "plugin", why: "", from: "codex", created: 1, state: "applied" },
    ],
    runs: [{ run: "x", task: "Check the page", at: "2026-10-28T12:00:00Z", result: "blocked", blocked: { reason: "needs-person" }, decisions: {}, criteria: [{ id: "c", level: "must", class: "person", result: "not-run", counted: false }] }],
  });
  assert.deepEqual(asks.map((a) => a.key), ["run:x", "setup:r1", "change:a"]);
  assert.equal(asks[1].title, "Set up projects pointer");
});

test("no title says what changes, and no reason says so", () => {
  const [a] = agentAsks({ proposals: [change("a", { title: "", files: ["03-skills/a/SKILL.md", "03-skills/b/SKILL.md"], asked: { by: "claude-code" } })] });
  assert.equal(a.title, "Change 2 files in Skills");
  assert.equal(a.why, "No reason given.");
  assert.equal(changeWords(["AGENTS.md"]), "Change 1 file");
  assert.equal(changeWords(["a/x.md", "b/y.md"]), "Change 2 files");
});

test("the app adds what to be warned about", () => {
  const parts = [{ title: "Harness research.finding: where it relaxes the gate" }];
  const [loose] = agentAsks({ proposals: [change("a", { title: "⚑ Harness research.finding v2: change c4", asked: { title: "Allow longer quotes" }, proposed_with: { parts } })] });
  assert.equal(loose.risk, "loosens a check");
  assert.equal(loose.failedFirst, true);
  const [github] = agentAsks({ proposals: [change("b", { files: [".github/workflows/ci.yml"], asked: {} })] });
  assert.equal(github.risk, "changes GitHub");
});

test("a harness report filed before its words were kept is still an agent's, in plain words", () => {
  const [a] = agentAsks({ proposals: [change("a", { title: "Harness research.finding v2: change c4", files: ["harnesses/research.finding.json"], why: "Harness proposal (plan 09 §4.1), research.finding v1 → v2.\nTask: x\nWhat the work required: A longer quote.\nProof: y" })] });
  assert.equal(a.title, "Change 1 file in Harnesses");
  assert.equal(a.why, "A longer quote.");
});
