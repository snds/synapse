// SY-53's words and ticks (L6.10). Run with `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { CleanupFinding } from "@/generated/CleanupFinding";
import type { CleanupScan } from "@/generated/CleanupScan";
import {
  actionLabel, archiveLabel, chosen, finishedWords, freesWords, groupStatus, groupTick, heldWords, initialTicks, itemName, openGroup,
  resultWords, settleWords, size, tickGroup,
} from "./model.ts";

const f = (over: Partial<CleanupFinding>): CleanupFinding => ({
  id: "orphan:a.md", rule: "cleanup.orphan", group: "orphan", path: "a.md", name: "a", kind: "knowledge", detail: "Never loaded",
  bytes: 2048, start_tokens: 0, remedy: { kind: "archive" }, safe: true, kept: false, ...over,
});

const findings: CleanupFinding[] = [
  f({ id: "orphan:03-skills/a", path: "03-skills/a/SKILL.md", kind: "skill", start_tokens: 40, bytes: 10_240 }),
  f({ id: "orphan:b.md", path: "b.md" }),
  f({ id: "orphan:c.md", path: "c.md", safe: false, held: "2 batons still link to it" }),
  f({ id: "orphan:d.md", path: "d.md", safe: false, kept: true }),
  f({ id: "misplaced:x", group: "misplaced", rule: "cleanup.misplaced", path: "x/SKILL.md", safe: false, remedy: { kind: "move", to: "03-skills/x" } }),
];
const scan: CleanupScan = {
  finished: "2026-11-17T07:02:00", files: 1284, findings, safe: 2, bytes: 12_288, tokens: 40, route_log: true, notes: [],
  groups: [
    { key: "orphan", rule: "cleanup.orphan", title: "Items nothing uses", reason: "No links, not loaded in 90 days", count: 4, bytes: 49_152, archives: true },
    { key: "misplaced", rule: "cleanup.misplaced", title: "Items in the wrong folder", reason: "The layout map puts them elsewhere", count: 1, bytes: 0, archives: false },
  ],
};

test("the result leads with what the ticks archive and what that frees", () => {
  assert.equal(finishedWords(scan), "Scan finished 07:02 // 1,284 files checked");
  assert.equal(resultWords(14), "14 items are safe to remove");
  assert.equal(resultWords(1), "1 item is safe to remove");
  assert.equal(resultWords(0), "Nothing is ticked to remove");
  assert.equal(freesWords(217_088, 1900), "Frees 212 KB and about 1,900 tokens at every session start.");
  assert.equal(freesWords(2048, 0), "Frees 2 KB.");
  assert.equal(archiveLabel(14), "Archive 14 items");
  assert.equal(archiveLabel(1), "Archive 1 item");
  assert.equal(size(0), "0 KB");
  assert.equal(size(3 * 1024 * 1024), "3.0 MB");
  assert.equal(groupStatus(scan.groups[0]), "4 // 48 KB");
});

test("the safe items start ticked; held and kept ones never are", () => {
  const ticks = initialTicks(scan);
  assert.deepEqual([...ticks], ["orphan:03-skills/a", "orphan:b.md"]);
  assert.equal(groupTick(ticks, "orphan", findings), true);
  const off = tickGroup(ticks, "orphan", findings, false);
  assert.equal(off.size, 0);
  assert.equal(groupTick(off, "orphan", findings), false);
  const back = tickGroup(off, "orphan", findings, true);
  assert.deepEqual([...back].sort(), ["orphan:03-skills/a", "orphan:b.md"], "the held and the kept stay out");
  const one = new Set(["orphan:b.md"]);
  assert.equal(groupTick(one, "orphan", findings), "some");
  const c = chosen(ticks, findings);
  assert.equal(c.list.length, 2);
  assert.equal(c.bytes, 12_288);
  assert.equal(c.tokens, 40);
  // A held id that sneaks into the ticks is still left out of the step.
  assert.equal(chosen(new Set(["orphan:c.md"]), findings).list.length, 0);
});

test("each item is named and offers its own action", () => {
  assert.equal(itemName(findings[0]), "a");
  assert.equal(itemName(findings[1]), "b.md");
  assert.equal(heldWords(findings[2]), "Held back: c.md. 2 batons still link to it.");
  assert.equal(actionLabel(findings[0]), null);
  assert.equal(actionLabel(findings[4]), "Move");
  assert.equal(actionLabel(f({ remedy: { kind: "trim" } })), "Move history");
  assert.equal(actionLabel(f({ remedy: { kind: "relink", link: "x", to: "y" } })), "Fix link");
  assert.equal(actionLabel(f({ remedy: { kind: "relink", link: "x" } })), "Unlink");
  assert.equal(actionLabel(f({ remedy: { kind: "combine", with: ["b"], overlap: {} } })), "Combine");
  assert.equal(actionLabel(f({ remedy: { kind: "sources" } })), "Open");
});

test("a link may name a group; otherwise the first is open", () => {
  assert.equal(openGroup(scan.groups, "misplaced")?.key, "misplaced");
  assert.equal(openGroup(scan.groups, "nope")?.key, "orphan");
  assert.equal(openGroup([], undefined), undefined);
  assert.equal(settleWords(3), "3 unsure items from the import look dead");
  assert.equal(settleWords(1), "1 unsure item from the import looks dead");
});
