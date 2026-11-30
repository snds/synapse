import assert from "node:assert/strict";
import { test } from "node:test";
import { askProject, askText, warpcoreAskUrl } from "./ask.ts";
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
