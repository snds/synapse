import assert from "node:assert/strict";
import { test } from "node:test";
import {
  EMPTY, answer, ask, changed, closestLine, fromCell, isAsked, load, meta, minutesLeft, questionLine, repliesOf, save, share, shortCount, skillsLine, stepKey, thread, topicStep,
} from "./interview.ts";
import type { InterviewProgress } from "../generated/InterviewProgress.ts";

const progress = (p: Partial<InterviewProgress>): InterviewProgress => ({
  current: 4, total: 7, answered: 3, follow_ups: 1, topics: [], used_seconds: 300, left_seconds: 480, budget_seconds: 900, ...p,
});

test("The interview's thread puts each question once, then its reply; a blank reply is a skip", () => {
  let s = ask(EMPTY, { key: stepKey("use", false), question: "use", follow_up: false, text: "What do you use agents for?", agent: true, at: "t1" });
  s = ask(s, { key: "use", question: "use", follow_up: false, text: "again", agent: false, at: "t2" });
  assert.equal(s.asked.length, 1, "a question is put once");
  s = answer(s, "  Design work  ", "t3");
  s = answer(s, "a second reply to the same question", "t4");
  assert.deepEqual(repliesOf(s), [{ question: "use", follow_up: false, text: "Design work" }]);
  s = ask(s, { key: stepKey("use", true), question: "use", follow_up: true, text: "Which most?", agent: false, at: "t5" });
  assert.ok(isAsked(s, "use:follow-up"));
  s = answer(s, "   ", "t6");
  assert.equal(s.replies[1].text, "skip");
  assert.equal(s.replies[1].follow_up, true);
  assert.deepEqual(thread(s).map((x) => x.kind), ["asked", "reply", "asked", "reply"]);
  assert.equal(answer(EMPTY, "nothing asked", "t").replies.length, 0);
});

test("Progress reads as SY-82 draws it: question n of 7, a bar, minutes left", () => {
  assert.equal(questionLine(progress({})), "Question 4 of 7");
  assert.equal(minutesLeft(progress({})), "About 8 minutes left");
  assert.equal(minutesLeft(progress({ left_seconds: 50 })), "About a minute left");
  assert.equal(minutesLeft(progress({ left_seconds: 0 })), "No questions left");
  assert.equal(share(progress({})), 43);
  assert.equal(meta("Synapse", "14:05", true), "Synapse // 14:05 // follow-up");
  assert.equal(meta("You", "14:06"), "You // 14:06");
  assert.deepEqual(topicStep({ id: "a", topic: "A", state: "skipped" }), { status: "done", label: "Skipped" });
  assert.deepEqual(topicStep({ id: "a", topic: "A", state: "next" }), { status: "upcoming", label: null });
});

test("The setup's table and metrics read as SY-84 draws them", () => {
  assert.equal(fromCell({ part: "filing", gives: "x", from: "By project", question: "filing" }), "“By project”");
  assert.equal(fromCell({ part: "about", gives: "x", from: "Research my public work", question: "research" }), "Research my public work");
  assert.equal(fromCell({ part: "method", gives: "x", from: null, question: "use" }), "Skipped");
  assert.equal(shortCount(1259), "1.3k");
  assert.equal(shortCount(940), "940");
  assert.equal(shortCount(12_400), "12k");
  assert.equal(skillsLine({ skills: 16, base_skills: 5, sources: 7, licensed: true, added_defaults: [] }), "5 base + 11 for you");
  assert.equal(closestLine({ name: "Designer or design lead" }, { name: "Solo developer" }, 2), "Closest starter persona: Designer or design lead, plus 2 parts from your answers.");
  assert.equal(closestLine({ name: "Everyday agent user" }, null, 0), "Closest starter persona: Everyday agent user.");
});

test("A saved interview comes back; storage that refuses never stops it", () => {
  const box = new Map<string, string>();
  const store = { getItem: (k: string) => box.get(k) ?? null, setItem: (k: string, v: string) => void box.set(k, v), removeItem: (k: string) => void box.delete(k) };
  const s = answer(ask(EMPTY, { key: "use", question: "use", follow_up: false, text: "Q", agent: false, at: "t" }), "Design", "t2");
  save(store, s);
  assert.deepEqual(load(store), s);
  save(store, EMPTY);
  assert.equal(box.size, 0);
  const broken = { getItem: () => { throw new Error("denied"); }, setItem: () => { throw new Error("denied"); }, removeItem: () => { throw new Error("denied"); } };
  assert.deepEqual(load(broken), EMPTY);
  save(broken, s);
  box.set("sy.interview.v1", "{not json");
  assert.deepEqual(load(store), EMPTY);
  assert.deepEqual(load(undefined), EMPTY);
});

test("Changing an answer rewrites that answer only; a blank one is a skip", () => {
  let s = answer(ask(EMPTY, { key: "use", question: "use", follow_up: false, text: "Q", agent: false, at: "t" }), "Design", "t2");
  s = answer(ask(s, { key: "use:follow-up", question: "use", follow_up: true, text: "F", agent: false, at: "t3" }), "Mostly design", "t4");
  s = answer(ask(s, { key: "apps", question: "apps", follow_up: false, text: "Q2", agent: false, at: "t5" }), "Claude", "t6");
  const c = changed(s, { use: "Writing", apps: " " });
  assert.deepEqual(repliesOf(c).map((r) => r.text), ["Writing", "Mostly design", "skip"]);
  assert.equal(c.asked.length, 3);
});
