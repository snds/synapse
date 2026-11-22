// The chat scoped to an item (L1.3, SY-02): the scope each screen gives it, what a bridge run
// says as a reply, and the proposals a run left. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { BridgeRun } from "../generated/BridgeRun.ts";
import { askPlaceholder, bridgeScope, chatAccount, clock, isItemPath, itemName, proposalMeta, proposalsOf, replyOf, scopeFor, type ProposalRef } from "./chat.ts";

const run = (more: Partial<BridgeRun> = {}): BridgeRun => ({
  id: "r1", account: "claude-code@personal", kind: "claude-code",
  scope: { item: "03-skills/figma-use/SKILL.md", label: "this skill" },
  state: "running", started: "2026-11-16T10:42:00Z", ended: null, events: [], answer: null, ...more,
});

test("a skill's screen scopes the chat to the skill", () => {
  const s = scopeFor("/skills", { skill: "03-skills/figma-use/SKILL.md" });
  assert.equal(s.item, "03-skills/figma-use/SKILL.md");
  assert.equal(s.title, "figma-use (skill)");
  assert.equal(s.label, "this skill");
  assert.deepEqual(bridgeScope(s), { item: "03-skills/figma-use/SKILL.md", label: "this skill" });
  assert.equal(scopeFor("/skill", { path: "03-skills/qa/SKILL.md" }).title, "qa (skill)");
});

test("notes, graph nodes and projects scope it too", () => {
  assert.equal(scopeFor("/library", { file: "08-knowledge/figma/plugin-api-gotchas.md" }).title, "plugin-api-gotchas (note)");
  assert.equal(scopeFor("/graph", { node: "06-context/session-log.md" }).item, "06-context/session-log.md");
  assert.equal(scopeFor("/projects", { project: "07-projects/26-app/SESSION-STATE.md" }).title, "26-app (project)");
});

test("a peek over the place wins", () => {
  const s = scopeFor("/health", { peek: "skill:03-skills/qa/SKILL.md" });
  assert.equal(s.title, "qa (skill)");
  // A peek whose id isn't a path leaves the place's own scope.
  assert.equal(scopeFor("/skills", { skill: "03-skills/a/SKILL.md", peek: "check:frontmatter:x.md" }).title, "a (skill)");
});

test("anywhere else, the chat is about the whole workspace", () => {
  for (const [path, search] of [["/", {}], ["/health", { issue: "x" }], ["/settings", {}], ["/skills", {}]] as const) {
    const s = scopeFor(path, search);
    assert.equal(s.item, null);
    assert.equal(s.title, "This workspace");
  }
  assert.equal(askPlaceholder(scopeFor("/", {})), "Ask about this workspace…");
  assert.equal(askPlaceholder(scopeFor("/skills", { skill: "03-skills/figma-use/SKILL.md" })), "Ask about figma-use…");
});

test("a scope is only ever a plain path inside the workspace", () => {
  for (const bad of ["/etc/passwd", "../up.md", "a/../../b", "C:/x", "a\nb", ""]) {
    assert.equal(isItemPath(bad), false, bad);
    assert.equal(scopeFor("/library", { file: bad }).item, null, bad);
  }
  assert.equal(itemName("notes/plan.md"), "plan");
});

test("the chat runs with the first account the bridge can run", () => {
  const a = (id: string, kind: "mcp-client" | "codex") => ({ id, kind, program: null, command: [], folder: null, identity: null, model: null, endpoint: null, signed_in_as: null });
  assert.equal(chatAccount([a("mcp-client@any", "mcp-client"), a("codex@work", "codex")])?.id, "codex@work");
  assert.equal(chatAccount([a("mcp-client@any", "mcp-client")]), null);
});

test("a running run streams, and says what it is doing", () => {
  assert.equal(replyOf(run()).phase, "waiting");
  const reading = replyOf(run({ events: [{ kind: "started", session: null, tools: [] }, { kind: "tool", name: "mcp__sy__directions" }] }));
  assert.equal(reading.state, "streaming");
  assert.equal(reading.phase, "reading");
  assert.deepEqual(reading.tools, ["directions"]);
  const writing = replyOf(run({ events: [{ kind: "text", text: "Two sources ship it." }] }));
  assert.equal(writing.phase, "writing");
  assert.equal(writing.text, "Two sources ship it.");
});

test("a finished run gives its answer; a failed one its reason; a stopped one says so", () => {
  const done = replyOf(run({ state: "done", ended: "2026-11-16T10:43:00Z", answer: "Keep yours.", events: [{ kind: "text", text: "draft" }] }));
  assert.equal(done.state, "done");
  assert.equal(done.text, "Keep yours.");
  const failed = replyOf(run({ state: "failed", events: [{ kind: "failed", why: "The agent gave no answer: it exited with code 1." }] }));
  assert.equal(failed.state, "error");
  assert.equal(failed.error, "The agent gave no answer: it exited with code 1.");
  assert.equal(replyOf(run({ state: "stopped" })).ended, "stopped");
});

test("a run's proposals are the ones saved while it ran, when it proposed", () => {
  const p = (id: string, created: string, state = "proposed"): ProposalRef => ({ id, title: id, created, files: ["a.md"], state });
  const all = [p("old", "2026-11-16T09:00:00Z"), p("mine", "2026-11-16T10:42:30Z"), p("taken", "2026-11-16T10:42:40Z", "applied"), p("later", "2026-11-16T11:00:00Z")];
  const ended = run({ state: "done", ended: "2026-11-16T10:43:00Z", events: [{ kind: "tool", name: "mcp__sy__propose_change" }] });
  assert.deepEqual(proposalsOf(ended, all).map((x) => x.id), ["mine"]);
  // A run that never proposed left none, whatever was saved meanwhile.
  assert.deepEqual(proposalsOf(run({ state: "done", ended: "2026-11-16T10:43:00Z" }), all), []);
  assert.equal(proposalMeta(all[1]), "Proposal // 1 file // nothing written yet");
});

test("the meta's clock is to the minute", () => {
  assert.match(clock("2026-11-16T10:42:31"), /^\d\d:\d\d$/);
  assert.equal(clock("not a time"), "");
});

test("the Workspace place scopes the chat to the item or the project it shows (L3.10)", () => {
  assert.equal(scopeFor("/workspace", { item: "03-skills/figma-use", from: "workspace" }).title, "figma-use (item)");
  assert.equal(scopeFor("/workspace", { tab: "projects", project: "07-projects/26-synapse" }).title, "26-synapse (project)");
  assert.equal(scopeFor("/workspace", {}).item, null);
});
