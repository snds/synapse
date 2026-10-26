// Workspace setup (D146): the doctor's report read into lines, and the pin in words. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { orderRequests, parseDoctor, permissionHolds, pinState, type SetupRequest } from "./setup.ts";

test("waiting requests come first, and a permission holds only for its scripts", () => {
  const r = (id: string, state: SetupRequest["state"], created: number): SetupRequest =>
    ({ id, installer: "plugin", arg: null, action: "install", why: "w", from: "codex", created, state, note: null });
  assert.deepEqual(orderRequests([r("a", "applied", 9), r("b", "waiting", 1), r("c", "waiting", 5)]).map((x) => x.id), ["c", "b", "a"]);
  const p = { installer: "plugin", fingerprint: "f1", granted: 1 };
  assert.equal(permissionHolds(p, "f1"), true);
  assert.equal(permissionHolds(p, "f2"), false);
  assert.equal(permissionHolds(p, null), false);
});

test("the doctor's lines sort problems first and name their installer", () => {
  const lines = parseDoctor(
    [
      "OK: hooks current",
      "NOTE: Claude gh config has no usable login — run: gh auth login",
      "DRIFT: ~/.claude/settings.json missing hook registrations — run workspace-doctor.sh --install-claude-overlay",
      "",
      "DRIFT: shims differ — run workspace-doctor.sh --install-shims=codex",
      "REPAIR FAILED (cp): /x",
    ].join("\n"),
  );
  assert.deepEqual(lines.map((l) => l.level), ["failed", "drift", "drift", "note", "info"]);
  assert.deepEqual(lines[1].installer, { action: "install", name: "claude-overlay" });
  assert.deepEqual(lines[2].installer, { action: "install", name: "shims", arg: "codex" });
  assert.equal(lines[3].installer, undefined);
});

test("the pin reads against the checkout and main", () => {
  const p = { pinned: "181f8bb1", checkout: "181f8bb1", branch: "fix/x", main: "06016739", pinned_on_main: false };
  assert.equal(pinState(p).tone, "warn");
  assert.match(pinState(p).text, /isn't on the main branch/);
  assert.equal(pinState({ ...p, pinned_on_main: true }).tone, "ok");
  assert.match(pinState({ ...p, pinned_on_main: true, checkout: "aaaaaaa1" }).text, /differs from the pinned rules/);
  assert.equal(pinState({ ...p, pinned: null }).tone, "warn");
});
