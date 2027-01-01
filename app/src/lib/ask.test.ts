import assert from "node:assert/strict";
import { test } from "node:test";
import { LINK_MAX, askProject, askText, isAppLink, warpcoreAskUrl, warpcoreDraftUrl } from "./ask.ts";
import type { ChatScope } from "./chat.ts";

const skill: ChatScope = { item: "07-projects/26-synapse/skills/figma-use/SKILL.md", label: "this skill", title: "figma-use (skill)", kind: "skill", key: "k" };
const whole: ChatScope = { item: null, label: null, title: "This workspace", kind: null, key: "workspace" };

test("Ask says what was asked, then the item", () => {
  assert.equal(askText({ scope: skill, question: "Why is this stale?" }), "Why is this stale?\n\nAbout figma-use (skill), at 07-projects/26-synapse/skills/figma-use/SKILL.md in my workspace.");
  assert.equal(askText({ scope: whole }), "About my workspace.");
  assert.match(askText({ scope: { ...skill, prompt: "Fix the gate" } }), /^Fix the gate\n\n/);
});

test("Ask finds the project folder under a projects area", () => {
  assert.equal(askProject(skill.item), "07-projects/26-synapse");
  assert.equal(askProject("projects/warpcore/README.md"), "projects/warpcore");
  assert.equal(askProject("03-skills/qa/SKILL.md"), null);
  assert.equal(askProject(null), null);
});

test("Ask opens Warpcore's ask address with the question and the project", () => {
  const url = new URL(warpcoreAskUrl("https://warpcore.example.com/", { scope: skill }, "Synapse"));
  assert.equal(url.origin + url.pathname, "https://warpcore.example.com/ask");
  assert.equal(url.searchParams.get("project"), "07-projects/26-synapse");
  assert.equal(url.searchParams.get("from"), "Synapse");
  assert.ok(url.searchParams.get("q")?.includes("figma-use (skill)"));
  assert.equal(new URL(warpcoreAskUrl("http://x.y", { scope: whole }, "S")).searchParams.has("project"), false);
});

test("A draft opens Warpcore's ask address with what to make, its subject and what was seen", () => {
  const url = new URL(warpcoreDraftUrl("https://warpcore.example.com/", { make: "skill", about: " R&D notes ", seen: "Same 3 steps.\nEach time: Edit a.md." }, "Synapse"));
  assert.equal(url.origin + url.pathname, "https://warpcore.example.com/ask");
  assert.deepEqual(Object.fromEntries(url.searchParams), { make: "skill", about: "R&D notes", from: "Synapse", q: "Same 3 steps.\nEach time: Edit a.md." });
  assert.equal(new URL(warpcoreDraftUrl("http://x.y", { make: "note", about: "a" }, "S")).searchParams.has("q"), false);
});

test("With Warpcore only on this computer, both links go to its app", () => {
  const ask = warpcoreAskUrl("warpcore://open", { scope: skill }, "Synapse");
  const draft = warpcoreDraftUrl("warpcore://open", { make: "note", about: "R&D" }, "Synapse");
  assert.ok(ask.startsWith("warpcore://open/ask?q="));
  assert.equal(draft, "warpcore://open/ask?make=note&about=R%26D&from=Synapse");
  assert.ok(isAppLink(draft));
  assert.equal(isAppLink("https://warpcore.example.com/ask?q=warpcore://"), false);
});

test("A long list of steps is cut so the link still opens", () => {
  const url = warpcoreDraftUrl("warpcore://open", { make: "skill", about: "a", seen: "Edit docs/plan/decisions.md, ".repeat(200) }, "Synapse");
  const q = new URL(url).searchParams.get("q") ?? "";
  assert.ok(url.length <= LINK_MAX && url.length > LINK_MAX - 200);
  assert.ok(q.startsWith("Edit docs/plan/decisions.md, ") && q.endsWith("…") && !q.endsWith("……"));
});
