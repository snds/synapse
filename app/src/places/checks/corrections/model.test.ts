// Course corrections (L3.7, SY-51): the rules the log follows. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Correction } from "../../../generated/Correction.ts";
import { chips, chosen, directionsWords, readWords, readerWords, scopeWords, shown, undoWords, unread, whenWords } from "./model.ts";

const c = (over: Partial<Correction>): Correction => ({
  id: "20261116-move-notes", proposal: "004-move-notes", state: "applied", at: "2026-11-16T18:41:00",
  title: "Move 2 notes to 08-knowledge", changed: "Moved 2 notes from 26-synapse to knowledge/", why: "Lessons outlast a project.",
  do: "Save lessons in 08-knowledge.", rule: "Routing map, workspace-ontology.md", scope: "workspace", paths: [],
  card: "## Notices from Synapse\n- Moved…\n", tokens: 62, read_by: [], directions: "current", follow_up: null, change: "sy-004-move-notes", ...over,
});

const NOW = new Date(2026, 10, 16, 20, 0);

test("the log says when as people scan it by time", () => {
  assert.equal(whenWords(new Date(2026, 10, 16, 18, 41).toISOString(), NOW), "Today 18:41");
  assert.equal(whenWords(new Date(2026, 10, 15, 9, 12).toISOString(), NOW), "Yesterday 09:12");
  assert.equal(whenWords(new Date(2026, 10, 12, 16, 20).toISOString(), NOW), "Thu 16:20");
  assert.equal(whenWords(new Date(2026, 10, 2, 8, 30).toISOString(), NOW), "2 Nov");
  assert.equal(whenWords("not a time", NOW), "");
});

test("the notice column says who has read it, counting each session once", () => {
  assert.equal(readWords(c({})), "Not read yet");
  const r = { session: "s1", surface: "claude-code", at: "2026-11-16T19:00:00Z" };
  assert.equal(readWords(c({ read_by: [r, { ...r, surface: "codex" }, { ...r, session: "s2" }] })), "Read by 2");
  assert.equal(readWords(c({ state: "undone" })), "Undone");
  assert.equal(unread(c({ state: "undone" })), false);
  assert.deepEqual(readerWords({ ...r, surface: null }, NOW).who, "s1");
});

test("the chips count all, the unread, and each project told", () => {
  const list = [
    c({ id: "a" }),
    c({ id: "b", scope: "project:26-synapse", read_by: [{ session: "s", surface: null, at: "x" }] }),
    c({ id: "c", scope: "project:26-synapse" }),
    c({ id: "d", scope: "project:29-unicron" }),
  ];
  assert.deepEqual(chips(list).map((x) => [x.value, x.count]), [["all", 4], ["unread", 3], ["project:26-synapse", 2], ["project:29-unicron", 1]]);
  assert.deepEqual(shown(list, "project:26-synapse").map((x) => x.id), ["b", "c"]);
  assert.deepEqual(shown(list, "unread").map((x) => x.id), ["a", "c", "d"]);
  assert.equal(shown(list, "all").length, 4);
  assert.equal(chosen(list, "c")?.id, "c");
  assert.equal(chosen(list, "gone"), undefined);
});

test("the record says who is told, where the directions stand, and what undo undoes", () => {
  assert.equal(scopeWords("workspace"), "Every agent in this workspace");
  assert.equal(scopeWords("project:26-synapse"), "Agents on 26-synapse");
  assert.equal(scopeWords("surface:cursor"), "Agents in cursor");
  assert.equal(directionsWords(c({ directions: "waiting" })), "An update waits for your review");
  assert.equal(directionsWords(c({ directions: "updated" })), "Updated; the old paths now fail their check");
  assert.equal(directionsWords(c({})), "Nothing to update");
  assert.equal(undoWords(c({})), "Undo this move");
  assert.equal(undoWords(c({ title: "Fix 3 dead links" })), "Undo this correction");
});
