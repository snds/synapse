// The interview's drafted skills (X16 fixes): kept across "Save and exit", dropped ones left out.
import assert from "node:assert/strict";
import { test } from "node:test";
import { kept, loadSkills, saveSkills, skillsParam } from "./interview-skills.ts";

test("drafted skills are kept in the window, and the dropped ones never reach the setup", () => {
  const box = new Map<string, string>();
  const storage = { getItem: (k: string) => box.get(k) ?? null, setItem: (k: string, v: string) => void box.set(k, v) };
  assert.deepEqual(loadSkills(storage), { skills: [], dropped: [] });
  const a = { name: "design-systems", kind: "hub" as const, level: "intermediate" as const, desc: "Keeps tokens consistent.", triggers: "tokens" };
  const b = { ...a, name: "planning", desc: "Plans.", triggers: "plan" };
  saveSkills(storage, { skills: [a, b], dropped: ["planning"] });
  const k = loadSkills(storage);
  assert.deepEqual(kept(k).map((s) => s.name), ["design-systems"]);
  assert.deepEqual(skillsParam(k), { skills: [a] });
  assert.deepEqual(skillsParam({ skills: [b], dropped: ["planning"] }), {});
  box.set("sy.interview.skills.v1", "{not json");
  assert.deepEqual(loadSkills(storage), { skills: [], dropped: [] });
});
