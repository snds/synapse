import assert from "node:assert/strict";
import { test } from "node:test";
import { PER_KIND, results, total, type Sources } from "./results.ts";

const from: Sources = {
  skills: [
    { path: "03-skills/uid-color-for-ui/SKILL.md", name: "uid-color-for-ui", description: "Colour for interfaces: a palette, contrast, dark mode.", tier: "spoke", hub: "lead-ui-designer" },
    { path: "03-skills/qa/SKILL.md", name: "qa", description: "Review and critique.", tier: "cross-cutting", hub: null },
  ],
  files: [
    { path: "08-knowledge/palette-notes.md", title: "Palette notes", node_type: "knowledge", class: "typed" },
    { path: "node_modules/palette/README.md", title: null, node_type: null, class: "excluded" },
    { path: "06-context/role.md", title: "Role", node_type: null, class: "unknown" },
  ],
  projects: [{ path: "07-projects/26-app/SESSION-STATE.md", title: "The app", next: "Ship the palette." }],
  settings: [
    { id: "appearance", label: "Appearance", group: "You", keywords: "theme dark light motion" },
    { id: "about", label: "About", group: "This device", keywords: "version update" },
  ],
};

test("no words, no results", () => {
  assert.deepEqual(results("", from), []);
  assert.deepEqual(results("   ", from), []);
  assert.equal(total(results("", from)), 0);
});

test("results are grouped by kind, the group with the best match first", () => {
  const groups = results("palette", from);
  // The file's name starts with the word (100); the skill only mentions it (below).
  assert.deepEqual(groups.map((g) => g.kind), ["knowledge", "skills"]);
  assert.deepEqual(groups[0].results, [{ kind: "knowledge", id: "08-knowledge/palette-notes.md", title: "08-knowledge/palette-notes.md", meta: "knowledge" }]);
  assert.deepEqual(groups[1].results, [{ kind: "skills", id: "03-skills/uid-color-for-ui/SKILL.md", title: "uid-color-for-ui", meta: "spoke // lead-ui-designer" }]);
  assert.equal(total(groups), 2);
});

test("excluded files are never found", () => {
  assert.ok(results("palette", from).every((g) => g.results.every((r) => !r.id.startsWith("node_modules/"))));
});

test("a settings section is found by its keywords, a project by its title", () => {
  assert.deepEqual(results("theme", from), [{ kind: "settings", results: [{ kind: "settings", id: "appearance", title: "Appearance", meta: "You" }] }]);
  assert.deepEqual(results("the app", from)[0], { kind: "projects", results: [{ kind: "projects", id: "07-projects/26-app/SESSION-STATE.md", title: "The app", meta: "Ship the palette." }] });
});

test("one kind can be asked for alone", () => {
  assert.deepEqual(results("palette", from, "skills").map((g) => g.kind), ["skills"]);
  assert.deepEqual(results("palette", from, "checks"), []);
});

test("a list still loading is left out, and a kind shows its best few", () => {
  assert.deepEqual(results("palette", { skills: from.skills }).map((g) => g.kind), ["skills"]);
  const many = { files: Array.from({ length: 40 }, (_, i) => ({ path: `08-knowledge/palette-${i}.md`, title: null, node_type: null, class: "unknown" })) };
  assert.equal(results("palette", many)[0].results.length, PER_KIND);
});

test("checks and harnesses are found too, each check's issue opened in its check", async () => {
  const { kindCounts } = await import("./results.ts");
  const more: Sources = {
    ...from,
    checks: [{ id: "links.resolve:a.md", check: "links.resolve", summary: "A link to the palette is broken", severity: "high", nodes: ["08-knowledge/a.md"] }],
    harnesses: [{ id: "palette.check", title: "Palette check", source: "the library", domain: "design" }],
  };
  const groups = results("palette", more);
  const checks = groups.find((g) => g.kind === "checks")!;
  assert.deepEqual(checks.results[0], { kind: "checks", id: "links.resolve:a.md", title: "A link to the palette is broken", meta: "links.resolve // 08-knowledge/a.md", parent: "links.resolve", severity: "high" });
  assert.equal(groups.find((g) => g.kind === "harnesses")!.results[0].meta, "palette.check // the library");
  // The chips count every kind, whatever chip is on.
  assert.equal(kindCounts(groups).checks, 1);
  assert.deepEqual(results("palette", more, "harnesses").map((g) => g.kind), ["harnesses"]);
});

test("a kind's own word finds that kind, and a proposed harness change is found and opens in Review", () => {
  const more: Sources = {
    ...from,
    checks: [{ id: "links.resolve:a.md", check: "links.resolve", summary: "A link is broken", severity: "high", nodes: ["08-knowledge/a.md"] }],
    harnesses: [{ id: "research.finding", title: "A research finding", source: "the library", domain: "research" }],
    proposals: [{ id: "002-harness-research-finding-v2", title: "Harness research.finding v2: allow quotes up to 40 words", state: "proposed" }],
  };
  const harnesses = results("harness", more).find((g) => g.kind === "harnesses")!;
  assert.deepEqual(harnesses.results.map((r) => r.id).sort(), ["002-harness-research-finding-v2", "research.finding"]);
  assert.equal(harnesses.results.find((r) => r.review)?.id, "002-harness-research-finding-v2");
  assert.ok(results("quotes", more).find((g) => g.kind === "harnesses")?.results.some((r) => r.review));
  assert.ok(results("check", more).some((g) => g.kind === "checks"));
});
