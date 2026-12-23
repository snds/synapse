import { test } from "node:test";
import assert from "node:assert/strict";
import { handledLine, isTrayWindow, linearEnding, rememberState, row, stateWords, trayModel, weekRow, type TrayInput } from "./model.ts";
import type { Need } from "../../shared/needs-you.ts";

const fixes: Need = {
  kind: "proposals", count: 2, fixes: 2, harnessChanges: 0, harnesses: 0,
  first: { id: "p1", title: "Shorten figma-use", harness: false }, titles: ["Shorten figma-use", "Shorten release-notes"], all: "fixes",
};
const idle: TrayInput = { first: null, rest: [], unreachable: false, worst: null, checked: "7:00 AM", name: "Brand" };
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
  assert.deepEqual(row(fixes).action.go, { to: "/health", search: { tab: "fixes" } });
  const one = row({ ...fixes, count: 4, fixes: 0, harnessChanges: 4, harnesses: 1, all: "harnesses" });
  assert.equal(one.title, "1 harness has 4 changes to choose from");
  assert.deepEqual(one.action.go, { to: "/harnesses", search: { tab: "review" } });
});

test("the popover's window is known by its address", () => {
  assert.equal(isTrayWindow("?view=tray"), true);
  assert.equal(isTrayWindow(""), false);
});

test("a Linear sign-in that runs out shows a week ahead, first, with Reconnect (G5)", () => {
  const day = 24 * 60 * 60 * 1000;
  const at = 100 * day;
  assert.equal(linearEnding({ signed_in: true, expires_at: at / 1000 }, at - 8 * day), undefined);
  assert.deepEqual(linearEnding({ signed_in: true, expires_at: at / 1000 }, at - 2 * day), { at, ended: false });
  assert.equal(linearEnding({ signed_in: true, expires_at: at / 1000 }, at + 1)?.ended, true);
  assert.equal(linearEnding({ signed_in: false, expires_at: null }, at), undefined);
  const m = trayModel({ first: null, rest: [], unreachable: false, name: "Brand", linear: { day: "Dec 25", ended: false } });
  assert.equal(m.title, "1 for you");
  assert.equal(m.rows[0].title, "Linear sign-in ends Dec 25");
  assert.deepEqual(m.rows[0].action, { label: "Reconnect", go: { to: "/settings", search: { section: "access" } } });
  assert.equal(m.dot, "urgent");
  const gone = trayModel({ first: null, rest: [], unreachable: false, name: "Brand", linear: { day: "Dec 25", ended: true } });
  assert.equal(gone.rows[0].title, "Linear signed out");
});

test("a helper down for a day is one quiet row: still all good, no dot (G6)", () => {
  const m = trayModel({ ...idle, helperDown: true });
  assert.equal(m.title, "All good");
  assert.equal(m.dot, null);
  assert.deepEqual(m.quiet.map((r) => [r.title, r.action.label]), [["The helper isn’t running", "Repair"]]);
  assert.deepEqual(trayModel(idle).quiet, []);
});

test("paused says when it resumes and still lists what waits (More › Pause)", () => {
  const m = trayModel({ ...idle, first: fixes, paused: "1:04 PM" });
  assert.equal(m.title, "Paused");
  assert.equal(m.sub, "Resumes at 1:04 PM");
  assert.equal(m.paused, true);
  assert.equal(m.rows.length, 1);
  assert.equal(trayModel(idle).paused, false);
});

test("on digest day the week is one quiet row that opens the digest (G16)", () => {
  const m = trayModel({ ...idle, week: { fixed: 4, added: 1, waiting: 0 } });
  assert.equal(m.title, "All good");
  assert.deepEqual(m.quiet.map((r) => r.detail), ["4 fixed, 1 new, nothing waiting"]);
  assert.deepEqual(weekRow({ fixed: 0, added: 2, waiting: 3 }).action.go, { to: "/health", search: { tab: "digest" } });
});

test("what upkeep did on its own is one quiet line, and nothing when it did nothing (G10)", () => {
  assert.equal(trayModel({ ...idle, handled: 3 }).handled, "Handled 3 things today");
  assert.equal(handledLine(1), "Handled 1 thing today");
  assert.equal(trayModel(idle).handled, null);
  assert.equal(trayModel({ ...idle, handled: 2, unreachable: true }).handled, null);
});

test("G11: each workspace shows its state as last seen here", () => {
  const saved = rememberState({}, "/w/personal", null, 1);
  const both = rememberState(saved, "/w/work", "review", 2);
  assert.deepEqual(Object.keys(both), ["/w/personal", "/w/work"]);
  const clock = (at: number) => `t${at}`;
  assert.equal(stateWords(both["/w/personal"], true, clock), "All good");
  assert.equal(stateWords(both["/w/work"], false, clock), "For you · t2");
  assert.equal(stateWords({ dot: "urgent", at: 3 }, false, clock), "Needs a fix · t3");
  assert.equal(stateWords(undefined, false, clock), "Open it to check");
  assert.equal(stateWords(undefined, true, clock), "Checking…");
});
