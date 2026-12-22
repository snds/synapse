import assert from "node:assert/strict";
import { test } from "node:test";
import type { CleanupScan } from "../../generated/CleanupScan";
import { nodeCleanup } from "./health.ts";

const find = (more: object) => ({ findings: [{ id: "orphan:a.md", rule: "cleanup.orphan", group: "orphan", path: "a.md", name: "a", kind: "knowledge", detail: "Never loaded", bytes: 1, start_tokens: 0, remedy: { kind: "archive" }, safe: true, kept: false, ...more }] }) as unknown as CleanupScan;

test("a file the scan names leads to its group and its fix", () => {
  assert.deepEqual(nodeCleanup(find({}), "a.md"), { group: "orphan", title: "Nothing links here · Never loaded", fix: "Archive or keep it" });
  assert.equal(nodeCleanup(find({ held: "2 batons still link to it" }), "a.md")?.fix, "Held back: 2 batons still link to it");
});

test("a file the person keeps, or the scan doesn't name, has no fix to offer", () => {
  assert.equal(nodeCleanup(find({ kept: true }), "a.md"), undefined);
  assert.equal(nodeCleanup(find({}), "b.md"), undefined);
  assert.equal(nodeCleanup(undefined, "a.md"), undefined);
});
