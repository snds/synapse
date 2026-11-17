// Checks' address keeps every parameter Health's took. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

const only = (s: Record<string, unknown>) => Object.fromEntries(Object.entries(validateSearch(s)).filter(([, v]) => v !== undefined));

test("the address keeps its name, so old links work", () => {
  assert.equal(PATH, "/health");
});

test("an issue, a severity, a fix and a run are kept as written", () => {
  assert.deepEqual(only({ issue: "frontmatter.portable:07-projects/18/SPEC.md", severity: "high", fix: "001-fix", run: "run-2" }), {
    issue: "frontmatter.portable:07-projects/18/SPEC.md", severity: "high", fix: "001-fix", run: "run-2",
  });
  for (const severity of ["critical", "high", "medium", "low", "info"]) assert.equal(validateSearch({ severity }).severity, severity);
  assert.equal(validateSearch({ severity: "urgent" }).severity, undefined);
  assert.equal(validateSearch({ issue: 4 }).issue, undefined);
});

test("the first view is Checks: `checks`, the old `issues`, no tab and an unknown tab all land there", () => {
  for (const tab of ["checks", "issues", undefined, "nonsense", 3]) assert.equal(validateSearch({ tab }).tab, undefined, String(tab));
});

test("the old tabs still land: fixes, tools, and scores as it shows today", () => {
  assert.equal(validateSearch({ tab: "fixes", fix: "001-fix-1-issue-in-1-file" }).tab, "fixes");
  assert.equal(validateSearch({ tab: "fixes", fix: "001-fix-1-issue-in-1-file" }).fix, "001-fix-1-issue-in-1-file");
  assert.deepEqual(only({ tab: "tools", run: "run-2" }), { tab: "tools", run: "run-2" });
  assert.equal(validateSearch({ tab: "scores" }).tab, "scores");
});

test("remedy=decision and from=decision still land", () => {
  assert.deepEqual(only({ remedy: "decision" }), { remedy: "decision" });
  assert.deepEqual(only({ issue: "a:b", from: "decision" }), { issue: "a:b", from: "decision" });
  assert.equal(validateSearch({ remedy: "agent" }).remedy, undefined);
  assert.equal(validateSearch({ from: "home" }).from, undefined);
});

test("a peek and focus ride along", () => {
  assert.deepEqual(only({ tab: "fixes", peek: "fixrun:fix-1", focus: 1 }), { tab: "fixes", peek: "fixrun:fix-1", focus: true });
});

test("a check's row and the chip are part of the address", () => {
  assert.deepEqual(only({ check: "links.resolve", show: "upkeep" }), { check: "links.resolve", show: "upkeep" });
  assert.deepEqual(only({ check: "skills.description-length@agent" }), { check: "skills.description-length@agent" });
  assert.equal(validateSearch({ show: "migration" }).show, "migration");
  for (const show of ["failing", "passing", 3, undefined]) assert.equal(validateSearch({ show }).show, undefined, String(show));
});

test("Findings and the weekly digest are views, and a digest is named by its week's first day (L7.2)", () => {
  assert.equal(validateSearch({ tab: "findings" }).tab, "findings");
  assert.deepEqual(only({ tab: "digest", digest: "2026-11-02" }), { tab: "digest", digest: "2026-11-02" });
});

test("Course corrections is a view, and a correction is named by its notice's id (L3.7)", () => {
  assert.equal(validateSearch({ tab: "corrections" }).tab, "corrections");
  assert.deepEqual(only({ tab: "corrections", correction: "20261116-move-notes" }), { tab: "corrections", correction: "20261116-move-notes" });
});
