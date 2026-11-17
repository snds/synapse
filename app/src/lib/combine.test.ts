import assert from "node:assert/strict";
import { test } from "node:test";
import { canCombine, combineMeta, combineScope, draftDiff, memberName, replyWords, takenSummary, type CombineResult, type OverlapRecord } from "./combine.ts";
import type { ChatScope } from "./chat.ts";

const overlap: OverlapRecord = {
  id: "ov-figma-use-1a2b3c4d",
  kind: "duplicate",
  members: [
    { item: { source: "vault", path: "skills/design/figma-use", kind: "skill", name: "figma-use" } },
    { item: { source: "obra/superpowers", path: "skills/figma-use", kind: "skill" } },
  ],
  recommendation: { outcome: "combine", reason: "Combine them." },
  state: "open",
};

const result: CombineResult = {
  proposal: { id: "042-combine", title: "Combine figma-use and figma-use into skills/design/figma-use-combined", why: "", created: "2026-11-16T12:00:00Z", state: "proposed", files: ["skills/design/figma-use-combined/SKILL.md", "sources.lock"] },
  draft: {
    text: "",
    lines: [
      { text: "---", from: [] },
      { text: "name: figma-use", from: [] },
      { text: "Read the file before you change it.", from: [0] },
      { text: "Check the component set first.", from: [1] },
      { text: "Say what you changed.", from: [] },
      { text: "", from: [] },
    ],
    taken: [
      { item: overlap.members[0].item, quotes: ["Read the file before you change it."], left_out: ["Old trigger line."], more_left_out: 0 },
      { item: overlap.members[1].item, quotes: ["Check the component set first.", "Another."], left_out: [], more_left_out: 0 },
    ],
    notes: [],
  },
  target: { key: "skills/design/figma-use-combined", file: "skills/design/figma-use-combined/SKILL.md", kind: "skill" },
  overlap: { ...overlap, state: "proposed", proposal: "042-combine" },
};

test("an overlap's chat is one thread per cluster, and only its label travels", () => {
  const s: ChatScope = combineScope(overlap);
  assert.equal(s.key, "overlap:ov-figma-use-1a2b3c4d");
  assert.equal(s.item, null);
  assert.equal(s.label, "overlap ov-figma-use-1a2b3c4d");
  assert.equal(s.title, "figma-use: 2 copies");
  assert.equal(s.overlap, overlap);
});

test("only open duplicates combine; contradicting rules never do", () => {
  assert.equal(canCombine(overlap), true);
  assert.equal(canCombine({ ...overlap, kind: "conflicting-rules" }), false);
  assert.equal(canCombine({ ...overlap, state: "proposed" }), false);
  assert.equal(canCombine({ ...overlap, members: overlap.members.slice(0, 1) }), false);
});

test("the draft shows each line and where it came from", () => {
  assert.deepEqual(draftDiff(result), [
    { kind: "file", text: "skills/design/figma-use-combined/SKILL.md" },
    { kind: "remove", text: "Old trigger line." },
    { kind: "context", text: "---" },
    { kind: "add", text: "name: figma-use" },
    { kind: "context", text: "Read the file before you change it." },
    { kind: "add", text: "Check the component set first.  # from obra/superpowers" },
    { kind: "add", text: "Say what you changed." },
  ]);
});

test("each source says what was kept and what was lost", () => {
  assert.deepEqual(takenSummary(result), [
    "figma-use (vault): 1 passage kept, 1 line left out",
    "figma-use (obra/superpowers): 2 passages kept",
  ]);
  assert.equal(memberName({ source: "x", path: "rules/style.mdc" }), "style");
  assert.equal(combineMeta(result), "Combine draft // 2 files // nothing written yet");
});

test("the reply's own words leave the draft and its passages to the card", () => {
  const text = 'Here it is.\n\n<draft>\n---\nname: x\n---\nBody\n</draft>\n<took from="1">\nBody\n</took>\n<took from="2">\nMore\n</took>\nAsk if you want changes.';
  assert.equal(replyWords(text), "Here it is.\n\nAsk if you want changes.");
});
