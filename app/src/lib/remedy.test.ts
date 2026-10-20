// What can be done about each issue (F20–F22): grouped by remedy, then by check. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Issue } from "../generated/Issue.ts";
import { blindKey, byRemedy, groupTitle, remedyOf, whyNotAgent } from "./remedy.ts";

const issue = (check: string, fix_kind: string, extra: Partial<Issue> = {}): Issue => ({
  check, fix_kind, severity: "high", category: "c", nodes: [`${check}.md`], count: 1, summary: "s", fix: "f", ...extra,
});
const hints = { automatic: ["frontmatter.portable"], not_for_agents: { "batons.size": "moves word for word" } };

test("each issue's remedy follows its fix kind and the service's hints", () => {
  assert.equal(remedyOf(issue("frontmatter.portable", "mechanical"), hints), "automatic");
  assert.equal(remedyOf(issue("facts.unknown", "mechanical"), hints), "decision", "mechanical but no automatic fix");
  assert.equal(remedyOf(issue("skills.description-length", "edit"), hints), "agent");
  assert.equal(remedyOf(issue("batons.size", "edit"), hints), "decision", "not for agents");
  assert.equal(remedyOf(issue("coverage.should-move", "move"), hints), "decision");
  assert.equal(remedyOf(issue("identity.present", "mechanical", { summary: "Migration pending: 9 nodes" }), hints), "migration");
  assert.equal(remedyOf(issue("skills.description-length", "edit"), hints, { waiting: new Set(["skills.description-length.md"]) }), "waiting");
  // An edit the estimate left out (its check needs the rest of the workspace) is yours, with why.
  const blind = { blind: new Map([[blindKey("links.resolve.md", "links.resolve"), "needs the rest of the workspace to check"]]) };
  assert.equal(remedyOf(issue("links.resolve", "edit"), hints, blind), "decision");
  assert.equal(whyNotAgent(issue("links.resolve", "edit"), hints, blind), "needs the rest of the workspace to check");
  assert.equal(whyNotAgent(issue("batons.size", "edit"), hints), "moves word for word");
  assert.equal(whyNotAgent(issue("skills.description-length", "edit"), hints, blind), undefined);
  assert.equal(remedyOf(issue("skills.description-length", "edit"), {}), "agent", "an older service sends no hints");
});

test("issues group by remedy in order, then by check, worst and largest first", () => {
  const list = [
    issue("coverage.should-move", "move", { severity: "medium" }),
    issue("skills.description-length", "edit", { nodes: ["a"] }),
    issue("skills.description-length", "edit", { nodes: ["b"] }),
    issue("frontmatter.portable", "mechanical", { severity: "medium" }),
    issue("walls.persona-content", "move", { severity: "critical", count: 56 }),
  ];
  const r = byRemedy(list, hints);
  assert.deepEqual(r.map((x) => [x.remedy, x.count]), [["automatic", 1], ["agent", 2], ["decision", 2]]);
  assert.deepEqual(r[2].groups.map((g) => [g.check, g.worst, g.files]), [["walls.persona-content", "critical", 56], ["coverage.should-move", "medium", 1]]);
  assert.equal(groupTitle(r[1].groups[0]), "Skill descriptions over the length limit");
  assert.equal(groupTitle({ check: "x.y", issues: [issue("x.y", "edit", { summary: "One thing." })], files: 1, worst: "high" }), "One thing.");
});
