import assert from "node:assert/strict";
import { test } from "node:test";
import type { Correction } from "../../generated/Correction.ts";
import type { ProjectChecks } from "../../generated/ProjectChecks.ts";
import type { SummaryRow } from "../../generated/SummaryRow.ts";
import {
  askTitle, cameFrom, checkRows, depthWords, entryText, entryWords, folderOrder, kindLabel, lastWritten, looseAsks, noticeWords, projectCorrections,
  projectLine, projectOrder, regenerateWords, shortHash, shownFolder, shownKind, staleFirst, stateWords, stepFault, stepWords, summaryWords,
  targetName, tokenWords, treeRows, validityWords,
} from "./model.ts";

const H = (c: string) => `sha256:${c.repeat(64).slice(0, 64)}`;

test("the tree leads with the four kinds, counts included, then other kinds that hold items", () => {
  const rows = treeRows({
    kinds: [
      { kind: "skill", items: 128, on: 120, muted: 8, off: 0 },
      { kind: "knowledge", items: 46, on: 46, muted: 0, off: 0 },
      { kind: "rule", items: 3, on: 3, muted: 0, off: 0 },
    ],
    folders: [
      { kind: "knowledge", folder: "08-knowledge/design", label: "design", items: 19 },
      { kind: "knowledge", folder: "08-knowledge/eng", label: "eng", items: 27 },
    ],
  });
  assert.deepEqual(rows.map((r) => `${r.level}:${r.label}:${r.count}`), [
    "0:Skills:128", "0:Knowledge:46", "1:design:19", "1:eng:27", "0:Frameworks:0", "0:Tools:0", "0:Rules:3",
  ]);
  assert.equal(kindLabel("mcp-server"), "MCP servers");
});

test("the kind on show is the address's, else the first main kind with items", () => {
  const kinds = [{ kind: "knowledge", items: 2, on: 2, muted: 0, off: 0 }];
  assert.equal(shownKind(kinds), "knowledge");
  assert.equal(shownKind(kinds, "tool"), "tool");
  assert.equal(shownKind([]), "skill");
});

test("states are words, never colour alone", () => {
  assert.equal(summaryWords("fresh"), "Current");
  assert.equal(summaryWords("stale"), "Out of date");
  assert.equal(summaryWords(null), "Not summarised");
  assert.equal(stateWords({ state: "muted", by: "source" }), "Muted");
  assert.equal(stateWords({ state: "off", by: "not-turned-on" }), "Not turned on");
  assert.equal(stateWords({ state: "off", by: "parked" }), "Parked");
  assert.equal(stateWords({ state: "off", by: "archived" }), "Archived");
  assert.equal(stateWords({ state: "off", by: "deleted" }), "Deleted");
  assert.equal(cameFrom({ source: "obra/superpowers", version: "v2" }), "obra/superpowers · v2");
  assert.equal(cameFrom({ source: "workspace", version: null }), "workspace");
  assert.equal(shortHash(H("4be1a07")), "4be1a07");
  assert.equal(shortHash(null), "none");
});

test("a direction's step says whether its file still matches", () => {
  const step = { path: "08-knowledge/design/x.md", hash: H("a"), depth: "full" as const, tokens: 40 };
  const check = { files: [], directions: 1, steps: 1, problems: [], stale: [{ file: "_directions/03-skills/figma-use.json", item: "03-skills/figma-use", steps: [{ path: step.path, fault: "changed" as const, recorded: H("a"), current: H("b") }] }] };
  assert.equal(stepWords(stepFault(check, "03-skills/figma-use", step), true), "Changed · recheck");
  assert.equal(stepWords(stepFault(check, "03-skills/other", step), true), "Hash matches");
  assert.equal(stepWords(null, false), "Not routed yet");
  assert.equal(depthWords("l1"), "Overview");
  assert.equal(tokenWords(1840), "1,840 tokens");
});

test("validity reads as days and a status; a bad date says so", () => {
  assert.deepEqual(validityWords({ from: "2026-10-02", until: null, superseded_by: null, status: "current", problem: null }), {
    from: "2 Oct 2026", until: "No end date", status: "In force",
  });
  assert.equal(validityWords({ from: null, until: "2020-01-01", superseded_by: null, status: "expired", problem: null }).status, "Expired");
  assert.equal(validityWords({ from: null, until: null, superseded_by: null, status: null, problem: "`valid_from` is \"soon\"" }).from, "Doesn't read");
  assert.equal(targetName("team:rules/merging.md", null), "merging.md");
  assert.equal(targetName("x", { name: "figma-canvas-designer" }), "figma-canvas-designer");
});

const row = (item: string, state: SummaryRow["state"], written: string | null = null): SummaryRow => ({
  item, path: `03-skills/${item}`, kind: "skill", state, l0: state === "missing" ? null : `${item} in a line.`, l1: null, written,
  recorded_hash: state === "missing" ? null : H("1"), current_hash: H(state === "stale" ? "2" : "1"),
});

test("summaries list the out-of-date entries first, and say what each needs", () => {
  const rows = [row(".", "fresh"), row("close-out", "fresh", "2026-11-13T21:47:00Z"), row("session-end", "stale", "2026-11-15T18:12:00Z"), row("pdf", "missing"), row("gone", "orphan")];
  assert.deepEqual(staleFirst(rows).map((r) => r.item), ["session-end", "gone", "pdf", "close-out", "."]);
  assert.equal(lastWritten(rows), "2026-11-15T18:12:00Z");
  assert.equal(regenerateWords({ stale: 9, missing: 0, orphan: 0 }), "Regenerate 9");
  assert.equal(regenerateWords({ stale: 0, missing: 0, orphan: 0 }), "Regenerate");
  assert.match(entryWords(row("x", "stale")), /1111111 then, 2222222 now/);
  assert.match(entryText(row("x", "stale")), /"source_hash"/);
  assert.match(entryText(row("x", "missing")), /No entry/);
  const folder = (f: string, stale: number) => ({ folder: f, file: `${f}/_summaries.json`, exists: true, problems: [], rows: [], fresh: 1, stale, missing: 0, orphan: 0 });
  const folders = [folder("08-knowledge", 0), folder("03-skills", 9)];
  assert.equal(folderOrder(folders)[0].folder, "03-skills");
  assert.equal(shownFolder(folders, "08-knowledge")?.folder, "08-knowledge");
  assert.equal(shownFolder(folders, "gone")?.folder, "03-skills");
});

const finding = (check: string, route: "ask" | "correction", summary: string) => ({
  issue: { check, severity: "low" as const, category: "project", nodes: [], count: 1, summary, fix: "", fix_kind: "edit" },
  rule: "layout:07-projects/*/SESSION-STATE.md", route, delivery: "live" as const,
});
const ask = (folder: string, project = true) => ({
  id: "chk-0000beef", folder, baton: null, project, kind: "do", question: "The Live handoff has no next action.", fix: "Add one.",
  check: "projects.next-action", rule: "layout:x", delivery: "live" as const, refs: [], since: "2026-11-16", age_days: 0,
});
const project = (folder: string, findings: ReturnType<typeof finding>[], asks: ReturnType<typeof ask>[], isProject = true): ProjectChecks => ({
  project: { folder, title: folder, baton: null, project: isProject, findings }, asks, filed: null,
});

test("a project's context checks name the four checks, then anything else found", () => {
  const p = project("07-projects/26-synapse", [finding("projects.next-action", "ask", "The Live handoff has no next action."), finding("projects.readme", "ask", "No README.")], [ask("07-projects/26-synapse")]);
  const rows = checkRows(p);
  assert.deepEqual(rows.map((r) => `${r.label}: ${r.result}`), ["Baton size: Pass", "Wrong layer: Pass", "Dead links: Pass", "Next action: Asks you", "README: Asks you"]);
  assert.equal(askTitle(p.project.folder, 1), "Only you can decide · 26-synapse · 1 ask");
});

test("projects with asks come first; loose asks go to the Workspace entry", () => {
  const list = [project("07-projects/29-unicron", [], []), project("07-projects/26-synapse", [], [ask("07-projects/26-synapse")]), project("07-projects", [], [ask("07-projects", false)], false)];
  assert.deepEqual(projectOrder(list).map((p) => p.project.folder), ["07-projects/26-synapse", "07-projects/29-unicron"]);
  assert.equal(looseAsks(list).length, 1);
  assert.deepEqual(projectLine(list[0], []), { mark: "Clear", line: "4 checks · all pass" });
  assert.equal(projectLine(list[1], []).mark, "1 ask");
});

test("a project's corrections are its own, newest first, with when the notice went out", () => {
  const c = (id: string, scope: string, at: string, state: Correction["state"] = "applied") => ({ id, scope, at, state }) as Correction;
  const list = [c("a", "project:26-synapse", "2026-11-16T18:40:00Z"), c("b", "workspace", "2026-11-16T18:41:00Z"), c("d", "project:26-synapse", "2026-11-16T18:41:00Z", "undone")];
  assert.deepEqual(projectCorrections(list, "07-projects/26-synapse").map((x) => x.id), ["d", "a"]);
  assert.equal(noticeWords(list[2]), "Undone");
  assert.match(noticeWords(list[0]), /^Sent \d\d:\d\d$/);
});
