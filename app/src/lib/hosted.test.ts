// The hosted surfaces checklist (item 13, D200): its order and its words. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { mixed, ordered, stateWords, summary, type HostedItem } from "./hosted.ts";

const item = (key: string, state: HostedItem["state"], extra: Partial<HostedItem> = {}): HostedItem => ({
  key, title: key, look: "somewhere", state, checked: null, due: "2026-11-08", problems: [], repos: [], ...extra,
});

test("problems come first, then what's due, soonest first, then what's done", () => {
  const list = [item("a", "ok", { due: "2026-11-20" }), item("b", "due", { due: "2026-11-09" }), item("c", "problem"), item("d", "due", { due: "2026-11-01" })];
  assert.deepEqual(ordered(list).map((i) => i.key), ["c", "d", "b", "a"]);
});

test("each state reads as a few words", () => {
  assert.equal(stateWords(item("a", "due")), "Due: never checked");
  assert.equal(stateWords(item("a", "due", { checked: "2026-10-01" })), "Due: last checked 2026-10-01");
  assert.equal(stateWords(item("a", "ok", { checked: "2026-11-01", due: "2026-12-01" })), "Checked 2026-11-01, next by 2026-12-01");
  assert.equal(stateWords(item("a", "problem")), "Needs a fix");
});

test("the summary counts what needs you", () => {
  assert.match(summary([]), /^Nothing to check/);
  assert.equal(summary([item("a", "ok")]), "All 1 checked. Each comes due again on its reminder date.");
  assert.equal(summary([item("a", "problem"), item("b", "due"), item("c", "due"), item("d", "ok")]), "1 needs a fix, 2 due, of 4.");
});

test("an environment with two personas is mixed", () => {
  const r = (persona: string) => ({ repo: "x", persona, identity: null, account: null, needs: "n", reached: null });
  assert.equal(mixed(item("e", "ok", { repos: [r("personal"), r("employer")] })), true);
  assert.equal(mixed(item("e", "ok", { repos: [r("personal"), r("personal")] })), false);
});
