import { test } from "node:test";
import assert from "node:assert/strict";
import { isTrayWindow, row, trayModel } from "./model.ts";
import type { Need } from "../../shared/needs-you.ts";

const fixes: Need = {
  kind: "proposals", count: 2, fixes: 2, harnessChanges: 0,
  first: { id: "p1", title: "Shorten figma-use", harness: false }, titles: ["Shorten figma-use", "Shorten release-notes"], all: "fixes",
};
const call: Need = { kind: "call", count: 1, call: { n: 1, service: "github", identity: "snds", tool: "git push", deadline: 0 } };

test("nothing waiting reads as all good, with when it was checked and no dot", () => {
  const m = trayModel({ first: null, rest: [], unreachable: false, worst: null, checked: "7:00 AM", name: "Brand" });
  assert.equal(m.title, "All good");
  assert.equal(m.sub, "Checked at 7:00 AM");
  assert.equal(m.dot, null);
  assert.equal(m.icon, "good");
});

test("things for you: counted as things, urgent first, the dot takes the worst", () => {
  const m = trayModel({ first: fixes, rest: [call], unreachable: false, worst: "medium", name: "Brand" });
  assert.equal(m.title, "3 for you");
  assert.equal(m.rows[0].tone, "urgent");
  assert.equal(m.rows[0].action.label, "Answer");
  assert.equal(m.dot, "urgent");
  assert.equal(m.icon, "warnings");
});

test("a stopped service says so in plain words, never the raw error", () => {
  const m = trayModel({ first: fixes, rest: [], unreachable: true, name: "Brand" });
  assert.equal(m.title, "Brand stopped");
  assert.equal(m.stopped, true);
  assert.equal(m.rows.length, 1);
  assert.equal(m.rows[0].action.label, "Restart");
  assert.equal(m.rows[0].title, "The service isn't running");
});

test("a failed start shows when it stopped; a second stop within the hour asks for Repair", () => {
  const stopped = trayModel({ first: null, rest: [], unreachable: false, name: "Brand", service: { state: "stopped", at: "11:52 AM" } });
  assert.equal(stopped.rows[0].title, "The service stopped at 11:52 AM");
  assert.deepEqual(stopped.rows[0].action.go, { service: "restart" });
  const again = trayModel({ first: null, rest: [], unreachable: false, name: "Brand", service: { state: "keeps-stopping" } });
  assert.equal(again.title, "Brand keeps stopping");
  assert.deepEqual(again.rows[0].action, { label: "Repair", go: { service: "repair" } });
});

test("one fix shows its own title; several say how many", () => {
  assert.equal(row({ ...fixes, count: 1, fixes: 1 }).title, "Shorten figma-use");
  assert.equal(row(fixes).title, "2 fixes to review");
  assert.deepEqual(row(fixes).action.go, { to: "/health", search: { show: "fixes" } });
});

test("the popover's window is known by its address", () => {
  assert.equal(isTrayWindow("?view=tray"), true);
  assert.equal(isTrayWindow(""), false);
});
