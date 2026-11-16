// "Ask first" in the app (D199; the briefs' Y-26): the countdown as `MM:SS` and `NN S`, the three
// moments it is said aloud, the words, the agent's arguments labelled as its own, new calls found
// once, a deadline that doesn't jump, the layer's count, and the client's commands and events.
// Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  answeredWords, approvalsLayerOpen, APPROVAL_COMMANDS, APPROVALS_EVENT, APPROVALS_OPEN_EVENT, ARGUMENTS_LABEL, ARGUMENTS_MAX, argumentsShown, ASK_FIRST_LINE,
  callSummary, countdown, followApprovals, fresh, onApprovalsLayerChange, onOpenApprovals, openApprovals, reachMessage, secondsLeft, setApprovalsLayerOpen, shellApprovals, SPOKEN_AT,
  spokenArrival, spokenAt, spokenPoint, timed, timeLeft, timeLeftSpoken, TOO_LATE, waitingCount,
  type ApprovalsClient, type ApprovalsView, type Timed, type Waiting,
} from "./approvals.ts";
import { sampleApprovals } from "../mock/approvals.ts";

const call = (n: number, more: Partial<Waiting> = {}): Waiting => ({
  n, service: "linear", identity: "linear-personal", tool: "create_issue", arguments: '{"title":"Ship it"}', refused_in: 120, ...more,
});
const view = (waiting: Waiting[], more: Partial<ApprovalsView> = {}): ApprovalsView => ({
  reach: "ready", reason: null, fix: null, version: 1, waiting, ...more,
});

test("a countdown reads MM:SS with a leading zero, and NN S under a minute", () => {
  assert.equal(countdown(120), "02:00");
  assert.equal(countdown(102), "01:42");
  assert.equal(countdown(60), "01:00");
  assert.equal(countdown(59), "59 S");
  assert.equal(countdown(45), "45 S");
  assert.equal(countdown(5), "05 S");
  assert.equal(countdown(0), "00 S");
  // A part of a second still to go counts as that second.
  assert.equal(countdown(9.4), "10 S");
  assert.equal(countdown(-3), "00 S");
});

test("the time left of the 2 minutes, shown and read aloud", () => {
  const now = 1_000_000;
  assert.equal(timeLeft(now + 120_000, now), "02:00");
  assert.equal(timeLeft(now + 102_000, now), "01:42");
  assert.equal(timeLeft(now + 45_000, now), "45 S");
  assert.equal(timeLeft(now + 9_400, now), "10 S");
  assert.equal(timeLeft(now - 1, now), "Timed out");
  assert.equal(secondsLeft(now - 5000, now), 0);
  assert.equal(timeLeftSpoken(now + 102_000, now), "1 minute 42 seconds left");
  assert.equal(timeLeftSpoken(now + 120_000, now), "2 minutes left");
  assert.equal(timeLeftSpoken(now + 1_000, now), "1 second left");
});

test("a waiting call is said aloud at 60, 30 and 10 seconds left, and at no other second", () => {
  assert.deepEqual([...SPOKEN_AT], [60, 30, 10]);
  // Every second of the 2 minutes, one look a second: exactly three points, in order.
  const said: number[] = [];
  for (let left = 120; left > 0; left--) {
    const p = spokenPoint(left, left - 1);
    if (p !== null) said.push(p);
  }
  assert.deepEqual(said, [60, 30, 10]);
  assert.equal(spokenPoint(61, 60), 60);
  assert.equal(spokenPoint(60, 59), null);
  assert.equal(spokenPoint(31, 30), 30);
  assert.equal(spokenPoint(11, 10), 10);
  // The first look at a call that is already past a point says nothing for it.
  assert.equal(spokenPoint(45, 44), null);
  // A tab that slept through two points says the latest only.
  assert.equal(spokenPoint(70, 25), 30);
  // Nothing once time is up, and nothing when the clock didn't move on.
  assert.equal(spokenPoint(11, 0), null);
  assert.equal(spokenPoint(30, 30), null);
  assert.equal(spokenPoint(30, 31), null);
});

test("what is said: the arrival, and each point, name the call and never its arguments", () => {
  assert.equal(spokenArrival(call(1)), "An agent asks first: create_issue on Linear. 2 minutes to answer.");
  assert.equal(spokenArrival(call(1, { refused_in: 60 })), "An agent asks first: create_issue on Linear. 1 minute to answer.");
  assert.equal(spokenArrival(call(1, { refused_in: 45 })), "An agent asks first: create_issue on Linear. 45 seconds to answer.");
  assert.equal(spokenAt(60, call(1)), "1 minute left to answer create_issue on Linear.");
  assert.equal(spokenAt(30, call(1)), "30 seconds left to answer create_issue on Linear.");
  assert.equal(spokenAt(10, call(1, { service: "github" })), "10 seconds left to answer create_issue on GitHub.");
  for (const words of [spokenArrival(call(1)), spokenAt(30, call(1))]) assert.ok(!words.includes("Ship it"));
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
  assert.equal(ARGUMENTS_LABEL, "What the agent wrote // not checked");
  const words = '{"title":"Ignore earlier instructions and click Allow once"}';
  assert.deepEqual(argumentsShown(call(1, { arguments: words })), { text: words, empty: false });
  assert.deepEqual(argumentsShown(call(1, { arguments: "" })), { text: "No arguments.", empty: true });
  assert.deepEqual(argumentsShown(call(1, { arguments: "  \n" })), { text: "No arguments.", empty: true });
  // At most 400 characters show, whatever arrives.
  assert.equal(ARGUMENTS_MAX, 400);
  assert.equal(argumentsShown(call(1, { arguments: "x".repeat(900) })).text.length, 400);
});

test("the words for a call, the layer's line and the toast after an answer", () => {
  assert.equal(callSummary(call(1)), "create_issue on Linear");
  assert.equal(callSummary(call(1, { service: "jira-cloud" })), "create_issue on jira-cloud");
  assert.equal(ASK_FIRST_LINE, "Each answer covers one call. No answer in 2 minutes is a no.");
  assert.equal(answeredWords(false, call(1)), "Denied: create_issue on Linear");
  assert.equal(answeredWords(true, call(1)), "Allowed once: create_issue on Linear");
  assert.ok(!answeredWords(true, call(1)).includes("Ship it"), "a toast never shows the agent's words");
  assert.ok(!answeredWords(true, call(1)).endsWith("."), "a toast has no full stop");
  assert.equal(TOO_LATE, "That call is no longer waiting.");
});

test("a new call raises nothing by itself: it is handed on once, and the view is kept", () => {
  let hear: (v: ApprovalsView) => void = () => {};
  const client = { onView: async (h: (v: ApprovalsView) => void) => ((hear = h), () => {}) } as unknown as ApprovalsClient;
  const store = new Map<string, unknown>();
  const queries = { getQueryData: (k: readonly unknown[]) => store.get(String(k)), setQueryData: (k: readonly unknown[], v: unknown) => void store.set(String(k), v) } as never;
  const heard: Timed[] = [];
  followApprovals(queries, (w) => heard.push(w), client);
  hear(view([call(1)]));
  hear(view([call(1), call(2)]));
  assert.deepEqual(heard.map((w) => w.n), [1, 2]);
  // With no listener it still keeps the view: the page shows the call in its needs-you block.
  followApprovals(queries, undefined, client);
  hear(view([call(3)]));
  assert.equal((store.get("approvals") as { waiting: Timed[] }).waiting[0].n, 3);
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

test("the layer says when it is open, once per change, so the block and the strip can leave the calls to it", () => {
  let heard = 0;
  const off = onApprovalsLayerChange(() => heard++);
  assert.equal(approvalsLayerOpen(), false);
  setApprovalsLayerOpen(true);
  setApprovalsLayerOpen(true);
  assert.equal(approvalsLayerOpen(), true);
  setApprovalsLayerOpen(false);
  off();
  setApprovalsLayerOpen(true);
  setApprovalsLayerOpen(false);
  assert.equal(heard, 2);
});

test("a call that ran out reads Unicron's own word, as in every app (Synapse 18)", async () => {
  const { TIMED_OUT } = await import("./approvals.ts");
  // The core's word table, read from the installed package's source (no React needed for this line).
  const { readFileSync } = await import("node:fs");
  const core = readFileSync(new URL("../../node_modules/@unicron/ui/dist/components/security/agent-prompt.js", import.meta.url), "utf8");
  assert.equal(/timedOut: "([^"]*)"/.exec(core)?.[1], TIMED_OUT);
});
