// Workspace setup (D146): the doctor's report read into lines, and the pin in words. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { parseDoctor, pinState } from "./setup.ts";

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
