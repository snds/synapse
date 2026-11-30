import assert from "node:assert/strict";
import { test } from "node:test";
import { helperWords, type HelperView } from "./helper.ts";

const base: HelperView = { status: "absent", bytes: 0, size: 1_100_000_000, available: true, fits: true, shared: false, last_used: null, error: null, removed: null, down: false };

test("the helper's row says where it is and offers one action (G6)", () => {
  assert.deepEqual(helperWords({ ...base, status: "ready", bytes: 1_100_000_000, shared: true }, "Warpcore"), { detail: "On this computer · 1.1 GB · shared with Warpcore", state: "Ready", action: null });
  assert.equal(helperWords(base, "W").action, "download");
  assert.equal(helperWords({ ...base, available: false }, "W").action, null);
  assert.match(helperWords({ ...base, fits: false }, "W").detail, /8 GB of memory and 3.1 GB free/);
  assert.equal(helperWords({ ...base, status: "failed", error: "the connection broke" }, "W").action, "retry");
  assert.match(helperWords({ ...base, status: "downloading", bytes: 400_000_000 }, "W").detail, /0.4 GB of 1.1 GB/);
  assert.equal(helperWords(undefined, "W").detail, "Looking…");
});
