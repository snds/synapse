// Create's wizard (Stage 3 item 9): the form becomes the engine's spec, and each step says what
// it still needs. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { devicesValue, emptyForm, emptySkill, problems, resize, slug, toSpec, withDrafted } from "./create.ts";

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

test("devices are counted and described, not named: each names itself when it signs in", () => {
  const one = emptyForm().devices;
  assert.deepEqual(one, [{ platform: "macos", use: "personal" }]);
  const three = resize(one, 3);
  assert.equal(three.length, 3);
  three[2] = { platform: "windows", use: "work" };
  assert.deepEqual(resize(three, 2), three.slice(0, 2), "fewer keeps the first ones");
  assert.equal(resize(three, 0).length, 1, "at least one");
  assert.equal(resize(three, 40).length, 6, "at most six");
  const s = toSpec({ ...emptyForm(), name: "Sam", devices: three });
  assert.equal(s.set["surfaces.devices"], "[macos-personal, macos-personal, windows-work]");
  assert.equal(s.set["surfaces.machines"], undefined, "no typed device names");
  assert.equal(devicesValue([{ platform: "linux", use: "other" }]), "[linux-other]");
});

test("a new draft replaces the last one, never the person's own skills or what they dropped", () => {
  const mine = { ...emptySkill(), title: "Bread baking", desc: "Bakes.", triggers: "bake" };
  const first = withDrafted([mine], [
    { name: "design-systems", desc: "Keeps tokens consistent.", triggers: "tokens" },
    { name: "bread-baking", desc: "A clash with mine.", triggers: "x" },
  ]);
  assert.deepEqual(first.map((s) => [s.title, !!s.drafted]), [["Bread baking", false], ["design-systems", true]]);
  const again = withDrafted(first, [
    { name: "research", desc: "Plans studies.", triggers: "study" },
    { name: "writing", desc: "Drafts posts.", triggers: "post" },
  ], new Set(["writing"]));
  assert.deepEqual(again.map((s) => s.name || slug(s.title)), ["bread-baking", "research"]);
  assert.deepEqual(toSpec({ ...emptyForm(), name: "Sam", skills: again }).skills[1], { name: "research", kind: "hub", level: "intermediate", desc: "Plans studies.", triggers: "study" });
});
