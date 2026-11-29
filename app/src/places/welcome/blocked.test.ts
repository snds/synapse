import { test } from "node:test";
import assert from "node:assert/strict";
import { blockedWords, serviceDown } from "./blocked-words.ts";

test("a stopped service reads as plain words with Restart; a second stop asks for Repair", () => {
  assert.deepEqual(blockedWords("Brand", false).action, "Restart");
  assert.equal(blockedWords("Brand", false).title, "Brand stopped");
  assert.equal(blockedWords("Brand", true).action, "Repair");
});

test("every way the app says the service is down is known as down", () => {
  assert.ok(serviceDown(new Error("the service isn't running, and its program isn't beside the app")));
  assert.ok(serviceDown("the service didn't start: refused"));
  assert.ok(serviceDown("can't start the service: denied"));
  assert.ok(!serviceDown(new Error("a file couldn't be read")));
});
