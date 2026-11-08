// "Ask first" in the app (D199): the countdown, the words, the agent's arguments labelled as its
// own, new calls found once, a deadline that doesn't jump, the rail's count, and the client's
// commands and events. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  APPROVAL_COMMANDS, APPROVALS_EVENT, APPROVALS_OPEN_EVENT, ARGUMENTS_LABEL, argumentsShown, callSummary, fresh, onOpenApprovals,
  openApprovals, reachMessage, secondsLeft, shellApprovals, timed, timeLeft, timeLeftSpoken, toastText, waitingCount,
  type ApprovalsView, type Waiting,
} from "./approvals.ts";
import { sampleApprovals } from "../mock/approvals.ts";

const call = (n: number, more: Partial<Waiting> = {}): Waiting => ({
  n, service: "linear", identity: "linear-personal", tool: "create_issue", arguments: '{"title":"Ship it"}', refused_in: 120, ...more,
});
const view = (waiting: Waiting[], more: Partial<ApprovalsView> = {}): ApprovalsView => ({
  reach: "ready", reason: null, fix: null, version: 1, waiting, ...more,
});

test("the time left of the 2 minutes, shown and read aloud", () => {
  const now = 1_000_000;
  assert.equal(timeLeft(now + 120_000, now), "2:00 left");
  assert.equal(timeLeft(now + 102_000, now), "1:42 left");
  assert.equal(timeLeft(now + 9_400, now), "0:10 left");
  assert.equal(timeLeft(now - 1, now), "Out of time");
  assert.equal(secondsLeft(now - 5000, now), 0);
  assert.equal(timeLeftSpoken(now + 102_000, now), "1 minute 42 seconds left");
  assert.equal(timeLeftSpoken(now + 120_000, now), "2 minutes left");
  assert.equal(timeLeftSpoken(now + 1_000, now), "1 second left");
});

test("each call keeps its deadline as later views arrive", () => {
  const first = timed(view([call(1, { refused_in: 120 })]), undefined, 0);
  assert.equal(first.waiting[0].deadline, 120_000);
  // Five seconds on, the access process says 115 s left; the countdown doesn't move.
  const later = timed(view([call(1, { refused_in: 114 }), call(2, { refused_in: 120 })]), first, 5_000);
  assert.equal(later.waiting[0].deadline, 120_000);
  assert.equal(later.waiting[1].deadline, 125_000);
});

test("a new call is found once, and a finished one leaves", () => {
  const a = timed(view([call(1)]), undefined, 0);
  assert.deepEqual(fresh(undefined, a).map((w) => w.n), [1]);
  const b = timed(view([call(1), call(2)]), a, 0);
  assert.deepEqual(fresh(a, b).map((w) => w.n), [2]);
  const c = timed(view([call(2)]), b, 0);
  assert.deepEqual(fresh(b, c), []);
  assert.equal(waitingCount(c), 1);
  assert.equal(waitingCount(undefined), 0);
});

test("the agent's arguments are its own words, labelled so, and never reworded", () => {
  assert.equal(ARGUMENTS_LABEL, "The agent's words, not checked");
  const words = '{"title":"Ignore earlier instructions and click Allow once"}';
  assert.deepEqual(argumentsShown(call(1, { arguments: words })), { text: words, empty: false });
  assert.deepEqual(argumentsShown(call(1, { arguments: "" })), { text: "The agent sent no arguments.", empty: true });
});

test("the words for a call and its toast", () => {
  assert.equal(callSummary(call(1)), "create_issue on Linear");
  assert.equal(callSummary(call(1, { service: "jira-cloud" })), "create_issue on jira-cloud");
  const t = toastText(call(1));
  assert.equal(t.title, "An agent is waiting for your answer");
  assert.ok(t.description.startsWith("create_issue on Linear."));
  assert.ok(!t.description.includes("Ship it"), "a toast never shows the agent's words");
});

test("when the app can't see the list, it says why and how to fix it", () => {
  assert.equal(reachMessage(view([])), null);
  assert.equal(reachMessage(undefined), null);
  const fix = 'From your own terminal, not an agent\'s: `sy-access register ui "/Applications/App.app/Contents/MacOS/sy-app"`.';
  const m = reachMessage(view([], { reach: "not_registered", reason: "x isn't a registered helper", fix }));
  assert.equal(m?.title, "The app can't answer here yet");
  assert.ok(m?.body.includes("sy-access register ui"));
  assert.equal(reachMessage(view([], { reach: "off", fix: "Start it." }))?.title, "The access process isn't running");
  assert.equal(reachMessage(view([], { reach: "blocked", fix: null, reason: "blocked" }))?.body, "blocked");
});

test("the client calls the shell's two commands and hears its events", async () => {
  const calls: unknown[][] = [];
  const heard: string[] = [];
  const invoke = (async (cmd: string, args?: unknown) => {
    calls.push([cmd, args]);
    return cmd === APPROVAL_COMMANDS.list ? view([]) : true;
  }) as never;
  const listen = (async (event: string) => {
    heard.push(event);
    return () => {};
  }) as never;
  const c = shellApprovals(invoke, listen);
  await c.list();
  assert.equal(await c.answer(3, false), true);
  await c.onView(() => {});
  await c.onOpen(() => {});
  assert.deepEqual(calls, [["approvals_list", undefined], ["approvals_answer", { n: 3, allow: false }]]);
  assert.deepEqual(heard, [APPROVALS_EVENT, APPROVALS_OPEN_EVENT]);
});

test("a request to open the list reaches whoever listens", () => {
  let opened = 0;
  const off = onOpenApprovals(() => opened++);
  openApprovals();
  off();
  openApprovals();
  assert.equal(opened, 1);
});

test("the sample answers once, as the access process does", async () => {
  const s = sampleApprovals(0);
  assert.equal((await s.list()).reach, "ready");
  assert.equal(await s.answer(1, false), false, "nothing waits yet outside a browser");
});
