// Making, editing and retiring a harness (L4.6, SY-44): the words the page shows. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { HarnessAuthoring } from "../generated/HarnessAuthoring.ts";
import {
  agentMeta, blankForm, canEdit, canRetire, chatScope, folio, gapActions, gapState, gapTitle, listOf, listText, overline, pageTitle, partCounts, readsOf, readsText,
  saveBlocked, statusWord, subtitle, weightWord, withGate, withoutGate,
} from "./harness-author.ts";

const draft = (more: Partial<NonNullable<HarnessAuthoring["draft"]>> = {}): NonNullable<HarnessAuthoring["draft"]> => ({
  id: "product.spec-review", title: "Spec review", version: 1, form: blankForm(), parts: [], gaps: [], changes: [], blocking: [], ...more,
});

const a = (more: Partial<HarnessAuthoring> = {}): HarnessAuthoring => ({
  id: "harness-draft-1", mode: "create", state: "ready", turns: [], run: null, draft: draft(), proposal: null, fills: {}, problems: [], ...more,
});

test("the head says what's being made and that nothing is saved", () => {
  assert.equal(overline(a()), "Harnesses // New");
  assert.equal(overline(a({ mode: "edit", draft: draft({ version: 3 }) })), "Harnesses // Edit // v3");
  assert.equal(pageTitle(a()), "New harness: Spec review");
  assert.equal(pageTitle(a({ draft: null, state: "empty" })), "New harness");
  assert.equal(pageTitle(a({ mode: "edit" })), "Edit harness: Spec review");
  assert.equal(subtitle(a({ turns: [{ who: "you", text: "hi", at: "", agent: null }] })), "Drafted from your chat. Not saved until you approve it.");
  assert.equal(subtitle(a()), "Drafted from the form. Not saved until you approve it.");
  assert.match(subtitle(a({ state: "saved" })), /Nothing changes until you apply it/);
  assert.equal(chatScope(a()), "New harness (draft)");
  assert.equal(agentMeta("claude-code"), "Synapse // Claude Code");
  assert.equal(agentMeta(null), "Synapse");
  assert.equal(chatScope(a({ mode: "edit" })), "product.spec-review (edit)");
});

test("the draft's table reads as SY-44 draws it", () => {
  assert.equal(folio(8), "008");
  assert.equal(statusWord({ status: "found", gap: null }), "Found");
  assert.equal(statusWord({ status: "gap", gap: 2 }), "Gap 2");
  assert.equal(statusWord({ status: "per-task", gap: null }), "Per task");
  assert.equal(partCounts([{ part: "read" }, { part: "read" }, { part: "read" }, { part: "step" }, { part: "step" }, { part: "gate" }]), "3 reads, 2 steps, 1 gate");
});

test("each gap offers its fill, then a file you have or accepting it", () => {
  assert.equal(gapTitle({ n: 1, title: "spec template" }), "Gap 1 // Spec template");
  const labels = (g: Parameters<typeof gapActions>[0]) => gapActions(g).map((x) => x.label);
  assert.deepEqual(labels({ action: "draft", own_file: "03-skills/spec/SKILL.md", state: "open" }), ["Draft it", "Use my own file"]);
  assert.deepEqual(labels({ action: "wire", own_file: null, state: "open" }), ["Wire it", "Accept the gap"]);
  assert.deepEqual(labels({ action: "none", own_file: null, state: "open" }), ["Accept the gap"]);
  assert.deepEqual(labels({ action: "draft", own_file: null, state: "accepted" }), ["Undo accept"]);
  assert.deepEqual(labels({ action: "draft", own_file: null, state: "filling" }), []);
  assert.equal(gapState({ state: "filling" }), "Proposed");
  assert.equal(gapState({ state: "open" }), null);
});

test("save says why it's off", () => {
  assert.equal(saveBlocked(a()), null);
  assert.equal(saveBlocked(a({ draft: draft({ blocking: ["2 gaps to fill or accept"] }) })), "2 gaps to fill or accept");
  assert.equal(saveBlocked(a({ draft: null, state: "empty" })), "Nothing drafted yet");
  assert.equal(saveBlocked(a({ state: "drafting" })), "The agent is drafting");
  assert.equal(weightWord({ weight: "loosens" }), "Loosens");
  assert.equal(weightWord({ weight: "meaning" }), "Changes meaning");
});

test("the form's lists and gates", () => {
  assert.deepEqual(listOf("review my spec,  spec review ,"), ["review my spec", "spec review"]);
  assert.equal(listText(["a", "b"]), "a, b");
  const f = blankForm();
  assert.equal(f.gates.length, 1);
  assert.equal(withoutGate(f, 0).gates.length, 1, "a harness keeps one gate");
  const two = { ...f, gates: [...f.gates, { ...f.gates[0], statement: "second" }] };
  assert.equal(withoutGate(two, 0).gates[0].statement, "second");
  assert.equal(withGate(two, 1, { level: "should" }).gates[1].level, "should");
  const reads = readsOf("skills: write spec, specs; knowledge: product specs; templates");
  assert.deepEqual(reads, [
    { kind: "skills", words: ["write spec", "specs"] },
    { kind: "knowledge", words: ["product specs"] },
    { kind: "skills", words: ["templates"] },
  ]);
  assert.equal(readsText({ reads }), "skills: write spec, specs; knowledge: product specs; skills: templates");
});

test("Synapse's own harness is never offered for editing or retiring", () => {
  assert.equal(canEdit({ id: "workspace.correction", problem: null, used: true }), false);
  assert.equal(canEdit({ id: "research.finding", problem: null, used: true }), true);
  assert.equal(canEdit({ id: "research.finding", problem: null, used: false }), false);
  assert.equal(canRetire({ id: "workspace.correction", origin: { kind: "workspace" } }), false);
  assert.equal(canRetire({ id: "product.spec-review", origin: { kind: "workspace" } }), true);
  assert.equal(canRetire({ id: "research.finding", origin: { kind: "library" } }), false);
});
