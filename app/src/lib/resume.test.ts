// The resume prompt (F9): it recalls the last entry, carries the baton's direction, names the
// baton to read first, and adds the tickets you chose. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ago, composePrompt, gist, lastEntry, recall } from "./resume.ts";

const project = {
  path: "07-projects/26-app/SESSION-STATE.md",
  title: "The App",
  modified: 0,
  profile: "personal-solo",
  persona: "personal",
  fields: { current_focus: "Stage 2.", next_action: "Bump the design system.", open_decisions: "None", blocked_on: "Signing." },
};
const moments = [
  { date: "2026-10-17T16:51:17-07:00", title: "Baton update", body: "", agent: "Someone", kind: "commit", source: project.path, commit: "abc", tier: "record" },
  {
    date: "2026-10-17",
    title: "A session",
    body: "SessionID: x\nAgent: Claude\nProject(s): 26-app\nSummary: Built the sheets and the profile.",
    agent: "Claude · Claude Code · Mac",
    kind: "session",
    source: "06-context/session-log.md",
    commit: null,
    tier: "recent",
  },
];

test("the recall skips bare commits and reads a session's summary", () => {
  assert.equal(lastEntry(moments)?.title, "A session");
  assert.equal(gist(moments[1]), "Built the sheets and the profile.");
  const r = recall(project, moments);
  assert.equal(r.when, "2026-10-17");
  assert.equal(r.decisions, undefined, "'None' says nothing");
  assert.equal(r.blocked, "Signing.");
});

test("the prompt recalls, directs, adds tickets and names the baton", () => {
  const p = composePrompt(project, moments, [
    { kind: "issue", number: 12, title: "Tray stays amber", url: "https://github.com/a/b/issues/12", updated: "", labels: [] },
  ], "Keep it small.");
  assert.match(p, /^Resume The App\./);
  assert.match(p, /Last time on The App \(2026-10-17, Claude · Claude Code · Mac\): A session\./);
  assert.match(p, /Built the sheets and the profile\./);
  assert.match(p, /Where it was heading: Stage 2\./);
  assert.match(p, /Next action: Bump the design system\./);
  assert.doesNotMatch(p, /Open decisions/);
  assert.match(p, /- Issue #12: Tray stays amber \(https:\/\/github\.com\/a\/b\/issues\/12\)/);
  assert.match(p, /Keep it small\./);
  assert.match(p, /Read 07-projects\/26-app\/SESSION-STATE\.md first/);
});

test("a project with no entries still resumes from its baton", () => {
  const p = composePrompt(project, []);
  assert.match(p, /Last time on The App: no entry yet\./);
  assert.match(p, /Next action: Bump the design system\./);
});

test("ago says recent days in words", () => {
  const now = Date.parse("2026-10-17T20:00:00");
  assert.equal(ago("2026-10-17", now), "today");
  assert.equal(ago("2026-10-16T09:00:00", now), "yesterday");
  assert.equal(ago("2026-10-14", now), "3 days ago");
  assert.equal(ago(undefined, now), "");
});

test("a split project's prompt names its long-term tier", () => {
  const older = { date: "2026-09-01", title: "The start", body: "x", agent: null, kind: "history", source: "07-projects/26-app/history/2026-09.md", commit: null, tier: "long-term" };
  const p = composePrompt(project, [...moments, older]);
  assert.match(p, /read the long-term tier first: 07-projects\/26-app\/history\/README\.md, then 06-context\/session-log-archive\.md/);
  assert.doesNotMatch(composePrompt(project, moments), /long-term tier/, "no history files, no line");
});
