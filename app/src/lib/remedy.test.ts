// What can be done about each issue (F20–F22): grouped by remedy, then by check. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Issue } from "../generated/Issue.ts";
import { blindKey, byRemedy, forYou, groupTitle, planOf, remedyOf, shortName, whyNotAgent } from "./remedy.ts";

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
  const portable = (...nodes: string[]) => groupTitle({ check: "frontmatter.portable", issues: nodes.map((n) => issue("frontmatter.portable", "mechanical", { nodes: [n] })), files: nodes.length, worst: "medium" });
  assert.equal(portable("03-skills/a/SKILL.md", "03-skills/b/SKILL.md"), "Skill frontmatter has incorrect formatting");
  assert.equal(portable("07-projects/18-x/SPEC.md"), "Project frontmatter has incorrect formatting");
  assert.equal(portable("03-skills/a/SKILL.md", "08-knowledge/n.md"), "Frontmatter has incorrect formatting");
  assert.equal(groupTitle({ check: "x.y", issues: [issue("x.y", "edit", { summary: "One thing." })], files: 1, worst: "high" }), "One thing.");
});

test("a run's plan says what needs fixing and what changes, by kind of fix", () => {
  const plan = planOf({
    asks: [
      { path: "03-skills/a/SKILL.md", issues: [{ check: "skills.description-length", fix: "Shorten it (D53).", change: "Each description is cut to 1,024 characters or fewer." }] },
      { path: "03-skills/b/SKILL.md", issues: [{ check: "skills.description-length", fix: "Shorten it (D53).", change: "Each description is cut to 1,024 characters or fewer." }, { check: "x.odd", fix: "Do **this**." }] },
    ],
  });
  assert.deepEqual(plan.map((p) => [p.check, p.files.length]), [["skills.description-length", 2], ["x.odd", 1]]);
  assert.equal(plan[0].what, "Shorten 2 skill descriptions");
  assert.equal(plan[0].change, "Each description is cut to 1,024 characters or fewer.", "the engine's plain sentence, not the fix's reference note");
  assert.equal(plan[1].change, "Do this.", "an older service's fix, without Markdown");
  assert.equal(shortName("03-skills/tidy/SKILL.md"), "tidy");
  assert.equal(shortName("06-context/memory/decision-3.md"), "decision-3");
});

test("upkeep is Synapse's: its own remedy, and not counted as yours (D193)", () => {
  const h = { ...hints, upkeep: { "batons.size": "moves by itself" } };
  assert.equal(remedyOf(issue("batons.size", "edit"), h), "upkeep");
  assert.equal(remedyOf(issue("batons.size", "edit"), hints), "decision", "an older service sends no upkeep");
  const all = [issue("batons.size", "edit"), issue("skills.description-length", "edit")];
  assert.deepEqual(forYou(all, h).map((i) => i.check), ["skills.description-length"]);
  assert.deepEqual(byRemedy(all, h).map((s) => s.remedy), ["agent", "upkeep"], "upkeep comes last");
});
