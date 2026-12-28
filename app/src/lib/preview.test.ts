// Preview and write (L6.7; SY-87, SY-88): the words each row, line and footer shows.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Placement } from "../generated/Placement.ts";
import type { PreviewRow } from "../generated/PreviewRow.ts";
import { badgeOf, copiesOf, fetchLine, fromOf, isFullPath, keptFits, keyId, kept, notedSkill, paneLabel, summary, writtenLine } from "./preview.ts";

const placement = (over: Partial<Placement>): Placement => ({
  name: "pdf", kind: "skill", place: "03-skills/pdf", mode: "copy", source: "anthropics-skills", path: "skills/pdf", commit: "e4bb5d960d87126ff3b3a8af1a104b7db67560ba", licence: "Apache-2.0", base: true, ...over,
});

const row = (over: Partial<PreviewRow>): PreviewRow => ({
  path: "AGENTS.md", origin: "default", from: "Synapse default: The starter contract", files: ["AGENTS.md"], bytes: 3000, lead: "AGENTS.md", text: "# AGENTS.md", tokens: 750, ...over,
});

test("The kept items are every placement but the dropped ones; only copies are fetched", () => {
  const ps = [placement({}), placement({ name: "fetch", kind: "mcp-server", place: null, mode: "link", source: "modelcontextprotocol-servers", path: "src/fetch" })];
  assert.deepEqual(kept(ps, new Set()).map(keyId), ["anthropics-skills/skills/pdf", "modelcontextprotocol-servers/src/fetch"]);
  assert.deepEqual(kept(ps, new Set(["anthropics-skills/skills/pdf"])).map(keyId), ["modelcontextprotocol-servers/src/fetch"]);
  assert.deepEqual(copiesOf(ps).map((p) => p.name), ["pdf"]);
});

test("A note on how a skill fits the person can be left out by its skill", () => {
  assert.equal(notedSkill(row({ path: "04-preferences/skills/pdf.md" })), "pdf");
  assert.equal(notedSkill(row({ path: "03-skills/pdf/" })), null);
  assert.equal(notedSkill(row({ path: "04-preferences/user-preferences.md" })), null);
  const fits = [{ skill: "pdf", changes: ["Skip the basics."] }, { skill: "docx", changes: ["Lead with the answer."] }];
  assert.deepEqual(keptFits(fits, new Set(["pdf"])).map((f) => f.skill), ["docx"]);
});

test("A row's badge is its licence from the catalog, else Yours", () => {
  assert.equal(badgeOf(row({})), "Yours");
  assert.equal(badgeOf(row({ origin: "catalog", licence: "MIT" })), "MIT");
  assert.equal(badgeOf(row({ origin: "link", licence: "Apache-2.0" })), "Apache-2.0");
  assert.equal(fromOf(row({ origin: "link", from: "microsoft/playwright-mcp" })), "microsoft/playwright-mcp · linked, nothing written");
  assert.equal(paneLabel(row({})), "AGENTS.md · Synapse default");
  assert.equal(paneLabel(row({ origin: "catalog", path: "03-skills/pdf/", lead: "03-skills/pdf/SKILL.md", from: "anthropics/skills", commit: "e4bb5d960d87" })), "03-skills/pdf/SKILL.md · anthropics/skills @ e4bb5d9");
});

test("The lines say how many files, where, and how the fetch went", () => {
  assert.equal(summary(41, "/Users/ada/Projects/workspace", true), "41 files, in a new git repo at /Users/ada/Projects/workspace. Select a file to read it.");
  assert.equal(summary(1, "", false), "1 file, in a new folder. Select a file to read it.");
  const ok = { key: { source: "s", path: "p" }, name: "pdf", state: "copied", files: 2 };
  const bad = { ...ok, name: "xlsx", state: "failed", files: 0, why: "couldn't fetch" };
  assert.equal(fetchLine([ok], 3, "docx"), "Getting 2 of 3: docx");
  assert.equal(fetchLine([ok, ok], 2), "2 items from the catalog, ready");
  assert.equal(fetchLine([ok, bad], 2), "1 of 2 ready · 1 will be linked instead");
  assert.equal(writtenLine("/Users/ada/ws", "3f9c2e1aa", 41), "Written to /Users/ada/ws · first commit 3f9c2e1 · 41 files");
  assert.equal(writtenLine("/Users/ada/ws", undefined, undefined), "Written to /Users/ada/ws");
});

test("Only a full path is a place to write", () => {
  assert.ok(isFullPath("/Users/ada/ws"));
  assert.ok(isFullPath("C:\\Users\\ada\\ws"));
  assert.ok(!isFullPath("ws"));
  assert.ok(!isFullPath("~/ws"));
});
