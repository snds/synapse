import assert from "node:assert/strict";
import { test } from "node:test";
import { PATH, validateSearch } from "./route.ts";

test("Devices opens on the device list; pairing is a view", () => {
  assert.equal(validateSearch({}).view, undefined);
  assert.equal(PATH, "/devices");
  assert.equal(validateSearch({ view: "pair" }).view, "pair");
  assert.equal(validateSearch({ view: "nope" }).view, undefined);
});

test("the recovery kit is a view of Devices", () => {
  assert.equal(validateSearch({ view: "recovery" }).view, "recovery");
});

test("sync and the home server are views of Devices (L5.19)", () => {
  assert.equal(validateSearch({ view: "sync" }).view, "sync");
  assert.equal(validateSearch({ view: "server" }).view, "server");
});
