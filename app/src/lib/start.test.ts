// Skip to a persona or blank (L6.6): a card's lines, the line under the grid, the skeleton's rows.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { StartCard } from "../generated/StartCard.ts";
import type { StartOptions } from "../generated/StartOptions.ts";
import { evidence, index, isPick, partRow, shared, stepOverline, stepTitle } from "./start.ts";

function card(over: Partial<StartCard>): StartCard {
  return {
    id: "everyday", number: 1, name: "Everyday agent user", summary: "Email, documents, planning and light research.", method: "knowledge-work-plugins productivity",
    filing: "A vault", gate: "Cite or say unsure; ask before send, pay or delete", default: true, skills: 14, skill_names: ["productivity", "enterprise-search", "internal-comms", "brand-guidelines"],
    connectors: ["Google Workspace", "Notion", "markitdown"], add_ons: 1, defaults: 9, ...over,
  };
}

test("a card says how many skills, the first three, two connectors and its gate", () => {
  assert.deepEqual(evidence(card({})), ["14 skills: productivity, enterprise-search, internal-comms", "Google Workspace, Notion · cite or say unsure"]);
  // A gate that starts with a name keeps its case; no connectors of its own leaves just the gate.
  assert.deepEqual(evidence(card({ skills: 1, skill_names: [], connectors: [], gate: "validate-data, plus reproducibility" })), ["1 skill", "validate-data, plus reproducibility"]);
});

test("the line under the grid names the shared base and the lightest persona", () => {
  const o: StartOptions = { personas: [card({}), card({ id: "data", default: false, name: "Data" })], base: { skills: ["docx", "pdf"], connectors: ["fetch"], defaults: [] } };
  assert.equal(shared(o), "All include AGENTS.md, 2 skills (docx, pdf) and the fetch connector. Lightest: Everyday agent user.");
  assert.equal(shared({ personas: [], base: { skills: [], connectors: [], defaults: [] } }), "All include AGENTS.md.");
});

test("a skeleton part is a file or a folder, with what it is for", () => {
  assert.deepEqual(partRow({ id: "contract", path: "AGENTS.md", files: ["AGENTS.md"] }), { path: "AGENTS.md", folder: false, files: 1, use: "The contract: who you are, and what agents must never do" });
  assert.equal(partRow({ id: "context", path: "06-context/", files: ["a", "b"] }).folder, true);
  assert.equal(partRow({ id: "new", path: "x", files: ["x"] }).use, "Other files");
});

test("an index has two digits, and a pick is blank or a persona the options list", () => {
  assert.equal(index(3), "03");
  const o: StartOptions = { personas: [card({})], base: { skills: [], connectors: [], defaults: [] } };
  assert.ok(isPick("blank", undefined));
  assert.ok(isPick("everyday", o));
  assert.ok(!isPick("astronaut", o));
});

test("every start screen says the section and the place within it", () => {
  const s = { current: 2, total: 4, title: "About you", sub: { current: 4, total: 7 } };
  assert.equal(stepTitle(s), "About you · 4 of 7");
  assert.equal(stepOverline(s, "question"), "Step 2 of 4 // About you · question 4 of 7");
  assert.equal(stepOverline({ ...s, sub: "optional" }), "Step 2 of 4 // About you · optional");
  assert.equal(stepTitle({ current: 3, total: 4, title: "Your setup" }), "Your setup");
  assert.equal(stepOverline({ current: 3, total: 4, title: "Your setup" }), "Step 3 of 4 // Your setup");
});
