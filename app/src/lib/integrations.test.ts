// The Integrations screen (item 16): names, the externals list and checking a change. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { changeProblem, externalsOf, personaTitle, pinWords, planLines, rowWhat, type ExternalsState, type IntegrationRow } from "./integrations.ts";

const row = (kind: "mcp" | "cli", name: string, service = "linear"): IntegrationRow => ({
  kind, name, service, identity: "x", account: null, status: "ok", status_detail: null, tool_policy: [], placed_in: [], endpoint: null,
});

test("personas and rows are named in words", () => {
  assert.equal(personaTitle("personal"), "Personal");
  assert.equal(personaTitle("employer"), "Work (employer)");
  assert.equal(personaTitle("family"), "Family");
  assert.equal(rowWhat(row("mcp", "linear-sy")), "linear's MCP server, through the gateway");
  assert.equal(rowWhat(row("cli", "gh", "github")), "GitHub's CLI, through the gh stand-in");
});

test("the externals list reads either shape the manager gives", () => {
  const s = (externals: unknown): ExternalsState => ({ present: true, trusted: true, hash: "h", trust: "t", list: { externals: externals as never } });
  assert.deepEqual(externalsOf(s({ rea: { kind: "npm" } })).map((e) => e.id), ["rea"]);
  assert.deepEqual(externalsOf(s([{ id: "a" }])).map((e) => e.id), ["a"]);
  assert.deepEqual(externalsOf({ present: false, trusted: false, hash: null, trust: "t", list: null }), []);
});

test("a change is checked before it's asked for", () => {
  assert.equal(changeProblem({ action: "add", id: "rea", npm: "@acme/rea@1.2.0" }), null);
  assert.equal(changeProblem({ action: "add", id: "tool", git: "https://github.com/o/r.git" }), null);
  assert.match(changeProblem({ action: "add", id: "Rea", npm: "x" })!, /lowercase/);
  assert.match(changeProblem({ action: "add", id: "x" })!, /one of them/);
  assert.match(changeProblem({ action: "add", id: "x", npm: "x; rm" })!, /npm/);
  assert.match(changeProblem({ action: "add", id: "x", git: "https://me:pw@e.com/r" })!, /https/);
  assert.match(changeProblem({ action: "remove", id: "x", reason: " " })!, /why/);
  assert.equal(changeProblem({ action: "rollback", id: "x" }), null);
});

test("a plan's steps read one per line", () => {
  assert.deepEqual(planLines({ ok: true, action: "add", id: "x", plan: [{ op: "write", path: ".mcp.json", detail: "add server" }, { op: "fetch" }] }), ["write · .mcp.json · add server", "fetch"]);
});

test("a pin reads as a version or a short commit", () => {
  assert.equal(pinWords("1.2.3"), "1.2.3");
  assert.equal(pinWords("a".repeat(40)), "aaaaaaaaaaaa");
  assert.equal(pinWords({ version: "2.0.0", integrity: "sha512-x" }), "2.0.0");
  assert.equal(pinWords(null), "none");
});
