// When access locks (D289): the choices, the one note, the shell's commands, and the browser sample.
import assert from "node:assert/strict";
import { test } from "node:test";
import { LOCK_CHOICES, lockNote, sampleAccessLock, shellAccessLock } from "./access-lock.ts";

test("offers sleep first, and says what locking with the screen costs", () => {
  assert.deepEqual(LOCK_CHOICES.map((c) => c.value), ["sleep", "screen", "never"]);
  assert.match(lockNote("screen") ?? "", /Agents can't use/);
  assert.equal(lockNote("sleep"), null);
  assert.equal(lockNote("never"), null);
  assert.equal(lockNote(null), null);
});

test("calls the shell's two commands", async () => {
  const calls: [string, unknown][] = [];
  const c = shellAccessLock((async (cmd: string, args?: unknown) => { calls.push([cmd, args]); }) as never);
  await c.state();
  await c.set("never");
  assert.deepEqual(calls, [["access_lock_state", undefined], ["access_lock_set", { when: "never" }]]);
});

test("the browser sample keeps the choice", async () => {
  const c = sampleAccessLock();
  assert.equal((await c.state()).when, "sleep");
  await c.set("screen");
  assert.equal((await c.state()).when, "screen");
});
