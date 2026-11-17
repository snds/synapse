// SY-52's words (L7.1, L7.3). Run with `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { MakeSkillOffer } from "@/generated/MakeSkillOffer";
import { draftHead, eachTime, needsYouBody, rowMetaOf, rowStatusOf, rowsByStage, skillName, windowWords } from "./model.ts";

const seen = [
  { session: "a", date: "2026-11-03", app: "Claude Code", project: "26-synapse" },
  { session: "b", date: "2026-11-07", app: "Codex", project: "32-warpcore" },
  { session: "c", date: "2026-11-11", app: "Cursor", project: "28-lockdown" },
];
const offer = (over: Partial<MakeSkillOffer> = {}): MakeSkillOffer => ({
  key: "ms-1", topic: "release notes", title: "Make release notes a skill", steps: ["Edit CHANGELOG.md", "Write docs/#-#-#.md", "Read a.md"],
  seen, state: "new", summary: "Same 3 steps in 3 sessions this month.", ...over,
});

test("an offer not drafted waits first among the rows to review; a drafted one leads", () => {
  const items = [
    { id: "p1", title: "Archive old rules", stage: "review" as const, step: "archive" as const },
    { id: "p2", title: "Add release-notes (skill)", stage: "review" as const, origin: "grow" },
    { id: "p3", title: "Split big batons", stage: "trial" as const, class: "rule", day: 9, of: 14, ends: "2026-11-22" },
  ];
  const fresh = offer({ key: "ms-2", title: "Make digest a skill" });
  const drafted = offer({ state: "drafted", proposal: "p2" });
  const rows = rowsByStage(items, [fresh, drafted]);
  assert.deepEqual(rows.review.map((r) => r.key), ["p2", "ms-2", "p1"]);
  assert.equal(rows.review[0].title, "Make release notes a skill");
  assert.equal(rowMetaOf(rows.review[0]), "Make this a skill // drafted");
  assert.equal(rowMetaOf(rows.review[1]), "Make this a skill // 3 sessions");
  assert.equal(rowMetaOf(rows.review[2]), "Archive what it replaced");
  assert.equal(rowMetaOf(rows.trial[0]), "Rule // ends 22 Nov");
  assert.equal(rowStatusOf(rows.trial[0]), "Day 9 of 14");
  assert.equal(rowStatusOf(rows.review[1]), "Review");
  assert.equal(rowStatusOf({ kind: "offer", key: "k", title: "t", offer: offer({ gathering: "g1" }) }), "Drafting");
});

test("the yellow block says what was seen, then what is ready", () => {
  assert.equal(needsYouBody(offer()), "Same 3 steps in 3 sessions this month.");
  const d = offer({ state: "drafted", draft: { path: "03-skills/release-notes/SKILL.md", text: "x", guess: "g", test: "t", window_days: 14 } });
  assert.equal(needsYouBody(d), "Same 3 steps in 3 sessions this month. Synapse drafted a release-notes skill and a test.");
  assert.equal(skillName("08-knowledge/a/b.md"), "b.md");
});

test("evidence, window and draft words", () => {
  assert.equal(eachTime(["Edit CHANGELOG.md", "Write docs/#-#-#.md"]), "Each time: Edit CHANGELOG.md, Write docs/N-N-N.md.");
  assert.equal(windowWords(14, new Date(Date.UTC(2026, 10, 15))), "14 days, ends 29 Nov");
  assert.equal(draftHead("a\nb\nc", 2), "a\nb\n…");
  assert.equal(draftHead("a\nb", 5), "a\nb");
});
