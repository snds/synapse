import assert from "node:assert/strict";
import { test } from "node:test";
import type { CoordClaim } from "../../generated/CoordClaim.ts";
import type { FamilyEdge } from "../../generated/FamilyEdge.ts";
import type { FamilyNode } from "../../generated/FamilyNode.ts";
import {
  appName, claimState, claimsWord, controlWord, edgeWords, filtered, itemWords, kindCounts, kindWord, layoutTree, left, pauseSentence, stateWord, until,
  workingOn, writeWord,
} from "./words.ts";

test("apps, control and state read as words, never only a colour", () => {
  assert.equal(appName("claude-code"), "Claude Code");
  assert.equal(appName("codex"), "Codex");
  assert.equal(appName("gemini-cli"), "Gemini CLI");
  assert.equal(appName("some-new-app"), "Some New App");
  assert.equal(appName(null), "Another place");
  assert.equal(controlWord("enforced"), "Enforced");
  assert.equal(controlWord("advised"), "Advised");
  assert.equal(stateWord({ state: "working", idle_s: 3 }), "Working");
  assert.equal(stateWord({ state: "paused", idle_s: 3 }), "Write paused");
  assert.equal(stateWord({ state: "idle", idle_s: 720 }), "Idle 12 min");
  assert.equal(stateWord({ state: "live", idle_s: null }), "Live");
  assert.equal(workingOn({ project: "26-synapse", title: "building the tray popover" }), "26-synapse · building the tray popover");
  assert.equal(workingOn({ project: "29-unicron", title: null }), "29-unicron");
  assert.equal(claimsWord(1), "1 claim");
  assert.equal(claimsWord(3), "3 claims");
});

test("time left is a plain duration, timed from receipt", () => {
  assert.equal(left(null), "While it runs");
  assert.equal(left(30), "Under a minute");
  assert.equal(left(18 * 60), "18 min");
  assert.equal(left(65 * 60), "1 h 05 min");
  assert.equal(until(null), null);
  assert.match(until(600, 0) ?? "", /^\d\d:\d\d$/);
});

test("the paused write's sentence names both apps, the file, and what git does", () => {
  const s = pauseSentence(
    { session: "cx", surface: "codex", control: "advised", path: "crates/sy-service/src/main.rs", holder: "cc", holder_surface: "claude-code", why: "first claim", held_s: 600 },
    0,
  );
  assert.match(s, /^Codex tried to edit crates\/sy-service\/src\/main.rs, which Claude Code has claimed until \d\d:\d\d\. Codex was warned, and git will block its commit/);
  const e = pauseSentence({ session: "a", surface: "claude-code", control: "enforced", path: "a.md", holder: "b", holder_surface: "cursor", why: "x", held_s: null });
  assert.match(e, /Cursor carries on with\. Claude Code was stopped/);
});

const row = (kind: string, extra: Partial<CoordClaim> = {}): CoordClaim => ({
  id: kind, item: "x", kind, session: "s", surface: "codex", device: "d", write: "holder", left_s: 3600, state: "held", waiting: null, project: "26-synapse", ...extra,
});

test("claims: kinds, chips, who may write and each state", () => {
  const rows = [row("skill"), row("baton"), row("file"), row("files"), row("plan-item"), row("branch"), row("rule")];
  const n = kindCounts(rows);
  assert.equal(n.all, 7);
  assert.equal(n.file, 2, "a file and files are one chip");
  assert.equal(n.skill, 1);
  assert.equal(filtered(rows, "file").length, 2);
  assert.equal(filtered(rows, undefined).length, 7);
  assert.equal(kindWord("plan-item"), "Plan item");
  assert.equal(kindWord("rule"), "Rule");
  assert.equal(itemWords(row("baton")), "26-synapse baton");
  assert.equal(itemWords({ ...row("files"), item: "relay/**" }), "relay/** in 26-synapse");
  assert.equal(writeWord("shared"), "Shared");
  assert.equal(writeWord("holder"), "Only holder");
  assert.equal(claimState(row("file")), "Held");
  assert.equal(claimState(row("file", { left_s: 240 })), "Ending soon");
  assert.equal(claimState(row("file", { state: "waiting", waiting: "codex" })), "Codex waiting");
  assert.equal(claimState(row("file", { state: "contested" })), "Contested");
});

const node = (session: string): FamilyNode => ({
  member: { session, parent: null, how: "started", via: null, repo: "/x/26-synapse/.git", surface: "claude-code", agent: "claude", model: null, branch: null, device: "d", began: 0 },
  state: "live",
  began: "",
});
const edge = (from: string, to: string | null, how: FamilyEdge["how"], extra: Partial<FamilyEdge> = {}): FamilyEdge => ({
  from, to, how, via: null, handoff: null, to_surface: null, pending: false, ...extra,
});

test("the family tree is drawn top to bottom, each edge labelled with what passed", () => {
  const nodes = [node("a"), node("b"), node("c"), node("d")];
  const edges = [edge("a", "b", "took-over", { via: "baton x" }), edge("b", "c", "forked"), edge("b", "d", "forked", { via: "branch codex/x" })];
  const at = layoutTree(nodes, edges);
  assert.deepEqual(at.get("a"), { row: 0, col: 0 });
  assert.deepEqual(at.get("b"), { row: 1, col: 0 });
  assert.deepEqual(at.get("c"), { row: 2, col: 0 });
  assert.deepEqual(at.get("d"), { row: 2, col: 1 });
  assert.equal(edgeWords(edges[0]), "Handoff · baton x");
  assert.equal(edgeWords(edges[2]), "Fork · branch codex/x");
  assert.equal(edgeWords(edge("c", null, "took-over", { pending: true, via: "baton" })), "Handoff, not taken yet · baton");
});
