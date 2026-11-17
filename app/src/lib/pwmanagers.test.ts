// Password-manager hand-offs (L5.17, SY-74): which save buttons work, the shell's commands, and
// the browser sample. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { canSave, manager, managerName, samplePw, shellPw, type PwFound } from "./pwmanagers.ts";

test("a save button works only for a manager that is installed and answers", () => {
  assert.equal(canSave("ready"), true);
  assert.equal(canSave("locked"), true, "a click says it's locked");
  assert.equal(canSave("signed-out"), true);
  assert.equal(canSave("missing"), false);
  assert.equal(canSave("unavailable"), false);
  const found: PwFound[] = [{ manager: "one-password", reach: "ready" }];
  assert.equal(manager(found, "one-password"), "ready");
  assert.equal(manager(found, "bitwarden"), "missing");
  assert.equal(manager(undefined, "lockdown"), "missing");
  assert.equal(managerName("one-password"), "1Password");
});

test("the shell's commands carry only the manager and the workspace's name", async () => {
  const calls: [string, unknown][] = [];
  const fake = (async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    return cmd === "pw_managers" ? [] : { made: true };
  }) as Parameters<typeof shellPw>[0];
  const c = shellPw(fake);
  await c.managers();
  await c.save("bitwarden", "snds/workspace");
  assert.deepEqual(calls, [
    ["pw_managers", undefined],
    ["pw_save", { manager: "bitwarden", workspace: "snds/workspace" }],
  ]);
  // The shell's refusal reads as an error with its words.
  const refused = shellPw((async () => {
    throw "Bitwarden is locked.";
  }) as Parameters<typeof shellPw>[0]);
  await assert.rejects(refused.save("bitwarden", "w"), (e: Error) => e.message === "Bitwarden is locked.");
});

test("the sample saves to a ready manager and refuses a locked one", async () => {
  const c = samplePw();
  const s = await c.save("one-password", "w");
  assert.ok(s.copies.some((x) => x.place === "one-password"));
  await assert.rejects(c.save("bitwarden", "w"), /locked/);
  await assert.rejects(c.save("lockdown", "w"), /isn't ready/);
});

test("pairing asks Lockdown's second approval, and only its no stops the join (L5.19)", async () => {
  const { pairingGoesAhead, secondApproval } = await import("./pwmanagers.ts");
  assert.equal(pairingGoesAhead("approved"), true);
  assert.equal(pairingGoesAhead("not-asked"), true);
  assert.equal(pairingGoesAhead("refused"), false);
  // Outside the app there is no Lockdown to ask.
  assert.equal(await secondApproval({ workspace: "w", device: "iPhone", kind: "phone", phrase: "a b c d" }), "not-asked");
});
