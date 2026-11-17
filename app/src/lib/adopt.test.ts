import assert from "node:assert/strict";
import { test } from "node:test";
import { adoptBlocked, checkRows, fileWhat, gateOverline, gateTitle, noServersLine, pinWords, scanWords, toolLabel, type Gate } from "./adopt.ts";

// SY-26 as drawn: test-driven-development from obra/superpowers, with a session-start hook.
const gate: Gate = {
  source: "obra-superpowers",
  item: "skills/test-driven-development",
  kind: "skill",
  name: "test-driven-development",
  mode: "copy",
  update: false,
  place: "skills/engineering/test-driven-development",
  lands_as: "skill",
  commit: "a3f9c21e0d4b5a6978877665544332211aabbccd",
  hash: "sha256:7c1e000000000000000000000000000000000000000000000000000000094b2",
  files: [
    { path: "skills/engineering/test-driven-development/SKILL.md", rel: "SKILL.md", what: "new", lines: 212, bytes: 9000 },
    { path: "skills/engineering/test-driven-development/anti-patterns.md", rel: "anti-patterns.md", what: "new", lines: 96, bytes: 4000 },
    { path: "skills/engineering/test-driven-development/hooks/hooks.json", rel: "hooks/hooks.json", what: "new", lines: 9, bytes: 200, tools: ["hook:hooks/hooks.json"] },
  ],
  hidden: [],
  comments: [],
  scan: [{ file: "hooks/hooks.json", line: 4, kind: "shell", found: "| sh" }],
  tools: [{ id: "hook:hooks/hooks.json", kind: "hook", file: "hooks/hooks.json", name: "SessionStart", detail: ["SessionStart: ./session-start.sh"] }],
  licence: { spdx: "MIT", file: "LICENSE", class: "bundle" },
  muted: true,
  blocked: [],
};

test("the header names the verb, the kind and the source", () => {
  assert.equal(gateOverline(gate), "Adopt // skill // obra-superpowers");
  assert.equal(gateTitle(gate), "Adopt test-driven-development");
  assert.equal(gateTitle({ ...gate, update: true }), "Update test-driven-development");
});

test("each file says what happens to it, and a tool's file says it needs a yes", () => {
  assert.equal(fileWhat(gate.files[0], gate.tools), "New · 212 lines");
  assert.equal(fileWhat(gate.files[2], gate.tools), "Hook · needs your yes");
  assert.equal(fileWhat({ ...gate.files[1], what: "changed", lines: 1 }, gate.tools), "Changed · 1 line");
});

test("the checks read as drawn", () => {
  const rows = checkRows(gate).map((r) => [r.check, r.result]);
  assert.deepEqual(rows, [
    ["Hidden characters (invisible Unicode)", "Passed · none found"],
    ["Skill scan: network calls, secrets, shell", "Passed · 1 shell call, in the hook"],
    ["Licence", "MIT · fine to copy"],
    ["Where it lands (your routing map)", "skills/engineering/"],
    ["Pinned to", "a3f9c21 · sha256 7c1e…94b2"],
  ]);
  assert.equal(pinWords({ ...gate, commit: undefined, version: "1.2.0" }), "version 1.2.0 · sha256 7c1e…94b2");
});

test("hidden text stops the gate and says so in the checks", () => {
  const stopped: Gate = {
    ...gate,
    hidden: [{ file: "SKILL.md", line: 4, column: 11, kind: "invisible", code: "U+200B", name: "zero-width space", excerpt: "Run tests.⟨U+200B⟩Then" }],
    blocked: ["Hidden text in 1 place: SKILL.md line 4 (zero-width space)."],
  };
  assert.deepEqual(checkRows(stopped)[0], { check: "Hidden characters (invisible Unicode)", result: "Stopped · 1 found", tone: "stop" });
  assert.equal(adoptBlocked(stopped, new Set(["hook:hooks/hooks.json"])), stopped.blocked[0]);
});

test("every tool is refused until it is ticked", () => {
  assert.match(adoptBlocked(gate, new Set()) ?? "", /^Tick what comes with it/);
  assert.equal(adoptBlocked(gate, new Set(["hook:hooks/hooks.json"])), null);
  assert.equal(toolLabel(gate.tools[0]), "Run its hook: SessionStart: ./session-start.sh");
  assert.equal(noServersLine(gate), "No MCP servers come with this skill.");
});

test("a warning licence and a secret are flagged, not stopped", () => {
  const g: Gate = { ...gate, licence: { spdx: "NONE", class: "never", warning: "It has no licence." }, scan: [{ file: "SKILL.md", line: 2, kind: "secret", found: "an AWS access key" }] };
  const rows = checkRows(g);
  assert.equal(rows[1].result, "Look · 1 possible secret");
  assert.equal(rows[2].result, "No licence · check it first");
  assert.equal(scanWords({ ...gate, scan: [] }), "Passed · nothing found");
});
