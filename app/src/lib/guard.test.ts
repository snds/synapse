// The destructive-tool guard in the app (L1.6, SY-05): the dialog's words carry the verb and the
// exact number, every file is named beside where it is kept, the countdown keeps its deadline,
// and the client's yes names the plan. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  askNotice, askRows, askWords, currentAsk, GUARD_COMMANDS, GUARD_EVENT, guardAnsweredWords, guardReachMessage, isMove, shellGuard, timedAsks,
  type GuardAsk, type GuardView,
} from "./guard.ts";

const ask = (n: number, more: Partial<GuardAsk> = {}): GuardAsk => ({
  n, tool: "propose_retire", agent: "claude-code", title: "Retire 2 items", why: "done",
  removes: ["notes/a.md", "notes/b.md"], creates: ["_archive/notes/a.md", "_archive/notes/b.md"],
  plan: "a".repeat(64), refused_in: 120, ...more,
});
const view = (waiting: GuardAsk[]): GuardView => ({ reach: "ready", reason: null, version: 1, waiting });

test("an archive names the verb and the exact number, in the title and the yes", () => {
  const w = askWords(ask(1));
  assert.equal(w.overline, "Archive // 2 items");
  assert.equal(w.title, "Archive these 2 items?");
  assert.equal(w.confirmLabel, "Archive 2 items");
  assert.match(w.description, /^Archived, not deleted\./);
  const one = askWords(ask(1, { removes: ["a.md"], creates: ["_archive/a.md"] }));
  assert.equal(one.title, "Archive this item?");
  assert.equal(one.confirmLabel, "Archive 1 item");
});

test("a move says where the item goes", () => {
  const m = ask(1, { removes: ["a.md"], creates: ["notes/a.md"] });
  assert.ok(isMove(m));
  const w = askWords(m);
  assert.equal(w.title, "Move this item?");
  assert.equal(w.confirmLabel, "Move 1 item");
  assert.equal(w.keptAt, "Moves to");
});

test("every file is named beside where its text is kept", () => {
  assert.deepEqual(askRows(ask(1)), [
    { item: "notes/a.md", kept: "_archive/notes/a.md" },
    { item: "notes/b.md", kept: "_archive/notes/b.md" },
  ]);
});

test("the ask that runs out first is shown, and a deadline doesn't jump", () => {
  const first = timedAsks(view([ask(1, { refused_in: 100 }), ask(2, { refused_in: 50 })]), undefined, 0);
  assert.equal(currentAsk(first)?.n, 2);
  const later = timedAsks(view([ask(1, { refused_in: 90 })]), first, 10_000);
  assert.equal(later.waiting[0].deadline, 100_000);
  assert.equal(currentAsk(undefined), undefined);
});

test("the notice says who asks and the time left", () => {
  assert.equal(askNotice(ask(1), 102_000, 0), "claude-code asks // 01:42 left");
  assert.equal(askNotice(ask(1), 0, 5_000), "claude-code asks // Timed out");
});

test("the toast and the reach words", () => {
  assert.equal(guardAnsweredWords(true, ask(1)), "Archive of 2 items sent to Proposals");
  assert.equal(guardAnsweredWords(false, ask(1)), "Cancelled: nothing proposed");
  assert.equal(guardReachMessage(view([])), null);
  assert.match(guardReachMessage({ reach: "not_registered", reason: "x" }) ?? "", /sy-access register ui/);
});

test("the client's yes names the plan, through the shell's own command", async () => {
  const calls: [string, unknown][] = [];
  const call = (async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    return true;
  }) as never;
  let heard = "";
  const on = (async (ev: string) => {
    heard = ev;
    return () => {};
  }) as never;
  const c = shellGuard(call, on);
  assert.equal(await c.answer(3, true, "p".repeat(64)), true);
  assert.deepEqual(calls[0], [GUARD_COMMANDS.answer, { n: 3, yes: true, plan: "p".repeat(64) }]);
  await c.onView(() => {});
  assert.equal(heard, GUARD_EVENT);
});
