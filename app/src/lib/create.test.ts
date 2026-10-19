// Create's wizard (Stage 3 item 9): the form becomes the engine's spec, and each step says what
// it still needs. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { emptyForm, emptySkill, problems, slug, toSpec } from "./create.ts";

test("the form becomes the engine's spec, with only what was filled in", () => {
  const f = { ...emptyForm(), name: "Priya Nair", role: "Staff UX researcher", interests: "Game design, 3D rendering", projects: "Checkout research\npocket dungeon", banned: "jargon" };
  f.skills = [
    { ...emptySkill(), title: "Lead UX researcher", level: "expert", seniority: "staff", desc: "Plans research.", triggers: "user research, research plan" },
    { ...emptySkill("lead-ux-researcher"), title: "UX synthesis", level: "expert", desc: "Turns notes into themes.", triggers: "affinity mapping" },
  ];
  const s = toSpec(f);
  assert.equal(s.id, "priya-nair");
  assert.equal(s.handle, "priya");
  assert.equal(s.set["contexts.personal.interests"], "[game-design, 3d-rendering]");
  assert.equal(s.set["preferences.banned"], "[jargon]");
  assert.equal(s.set["contexts.work.summary"], undefined, "nothing left empty");
  assert.deepEqual(s.projects, ["checkout-research", "pocket-dungeon"]);
  assert.deepEqual(s.skills[0], { name: "lead-ux-researcher", kind: "hub", level: "expert", seniority: "staff", desc: "Plans research.", triggers: "user research, research plan" });
  assert.equal(s.skills[1].hub, "lead-ux-researcher");
  assert.equal(slug("  Research & Notes! "), "research-notes");
});

test("each step says what it still needs", () => {
  const f = emptyForm();
  assert.deepEqual(problems(f, 0), ["Your name"]);
  assert.deepEqual(problems({ ...f, name: "A" }, 0), []);
  assert.deepEqual(problems({ ...f, agents: [] }, 1), ["At least one app"]);
  const skills = [{ ...emptySkill(), title: "Close out", desc: "x", triggers: "y" }, { ...emptySkill("nowhere"), title: "Spoke", desc: "", triggers: "" }];
  assert.deepEqual(problems({ ...f, skills }, 3), [
    "Skill 1: close-out is one of the skills every workspace already has",
    "Skill 2: what it does",
    "Skill 2: at least one phrase that should load it",
    "Skill 2: the hub it belongs to",
  ]);
});
