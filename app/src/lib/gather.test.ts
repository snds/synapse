// "Gather what I already know" (L1.7, SY-03): the words the draft page shows. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Gathering } from "../generated/Gathering.ts";
import { blockLabel, draftTitle, gatherTopic, offersSkill, overline, shortHash, sourcesTitle, subtitle, tokens, whereOf } from "./gather.ts";

const g = (more: Partial<Gathering> = {}): Gathering => ({
  id: "gather-1", topic: "release notes", kind: "note", state: "drafting", path: "08-knowledge/writing/release-notes.md",
  text: "---\ntitle: Release Notes\n---\n", sources: [], run: "r1", proposal: null, reasons: [], notes: [], ...more,
});

test("the chat's words name the topic to gather", () => {
  assert.equal(gatherTopic("Gather what I already know about release notes"), "release notes");
  assert.equal(gatherTopic("gather what we know on  dark-mode palettes?"), "dark-mode palettes");
  assert.equal(gatherTopic('Gather what I know about "release notes".'), "release notes");
  assert.equal(gatherTopic("What do I know about release notes?"), null);
  assert.equal(gatherTopic("Gather what I already know about"), null);
});

test("the head says what the draft is and where it stands", () => {
  assert.equal(draftTitle("release notes"), "Release notes");
  assert.equal(overline(g()), "Workspace // New note // draft");
  assert.equal(overline(g({ kind: "skill", state: "proposed" })), "Workspace // New skill // proposal");
  assert.match(subtitle(g({ sources: [{ n: 1, source: "workspace", path: "a.md", hash: "h", name: "a", took: null }] })), /from 1 local source\./);
  assert.match(subtitle(g({ state: "proposed" })), /nothing is written until you approve it/);
});

test("the code block names the path and the size", () => {
  assert.equal(tokens("abcd"), 1);
  assert.equal(tokens("abcde"), 2);
  assert.equal(blockLabel(g()), "08-knowledge/writing/release-notes.md // outline // 8 tok");
  assert.equal(blockLabel(g({ state: "proposed" })).split(" // ")[1], "proposed");
});

test("sources show where they are and a short hash", () => {
  assert.equal(shortHash(`sha256:${"9f".repeat(32)}`), "sha256:9f9f9f9f9f9f");
  assert.equal(whereOf({ source: "workspace", path: "06-context/session-log.md" }), "06-context/session-log.md");
  assert.equal(whereOf({ source: "superpowers", path: "skills/finishing-a-branch" }), "superpowers · skills/finishing-a-branch");
  assert.equal(sourcesTitle(g()), "Sources it found // all local");
  assert.equal(sourcesTitle(g({ state: "proposed" })), "Sources it used // all local");
});

test("a drafted note can be made a skill; a skill or a draft in progress can't", () => {
  assert.equal(offersSkill(g({ state: "proposed" })), true);
  assert.equal(offersSkill(g({ state: "refused" })), true);
  assert.equal(offersSkill(g()), false);
  assert.equal(offersSkill(g({ kind: "skill", state: "proposed" })), false);
});
