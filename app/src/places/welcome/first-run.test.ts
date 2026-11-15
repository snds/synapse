import assert from "node:assert/strict";
import { test } from "node:test";
import { shouldShowFirstRun } from "./first-run.ts";

const due = { read: true, answered: false, found: 2, placed: 0 };

test("first run shows once: after a good read, with agent apps found and none connected", () => {
  assert.equal(shouldShowFirstRun(due), true);
});

test("it waits for what is still being read, and never comes back once answered", () => {
  assert.equal(shouldShowFirstRun({ ...due, read: false }), false);
  assert.equal(shouldShowFirstRun({ ...due, answered: undefined }), false);
  assert.equal(shouldShowFirstRun({ ...due, found: undefined }), false);
  assert.equal(shouldShowFirstRun({ ...due, placed: undefined }), false);
  assert.equal(shouldShowFirstRun({ ...due, answered: true }), false);
});

test("nothing to connect, or already connected: no first run", () => {
  assert.equal(shouldShowFirstRun({ ...due, found: 0 }), false);
  assert.equal(shouldShowFirstRun({ ...due, placed: 1 }), false);
});
