// Updates (U4): unicron's status words hold this app's, what About and the palette offer in each
// state, the rail's badge, and the client's commands and event. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { canCheckForUpdates, updateLine, updateWords } from "@unicron/ui/update-status";
import {
  runUpdate, shellUpdates, updateBadge, updateOffers, UPDATE_EVENT, type UpdateClient, type UpdateState, type UpdateStatus,
} from "./updates.ts";
import { sampleUpdates } from "../mock/updates.ts";

const APP = "Appname";
const base: UpdateStatus = {
  version: "0.1.0", channel: "local", enabled: true, off: null, auto_check: true, state: "idle",
  percent: null, offered: null, error: null, link: null, link_why: null, asked: false,
};
const at = (state: UpdateState, more: Partial<UpdateStatus> = {}): UpdateStatus => ({ ...base, state, ...more });
const STATES: UpdateState[] = ["idle", "checking", "up_to_date", "downloading", "ready", "available", "failed"];

/** A client that records what it was asked. */
function fake(): UpdateClient & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    status: async () => { calls.push("status"); return base; },
    check: async () => { calls.push("check"); },
    restart: async () => { calls.push("restart"); },
    setAuto: async (on) => { calls.push(`auto:${on}`); },
    reload: async () => { calls.push("reload"); },
    onStatus: async () => () => {},
  };
}

// About passes no `words`: unicron's defaults are this app's, and these keep them so.
test("the status line for every state", () => {
  assert.equal(updateLine(at("idle", { channel: "main" }), APP), "Appname checks for updates when it opens and every six hours.");
  assert.equal(updateLine(at("idle", { channel: "local" }), APP), "Appname looks for a new build from this Mac every five minutes.");
  assert.equal(updateLine(at("idle", { auto_check: false }), APP), "Automatic checks are off. Check whenever you like.");
  assert.equal(updateLine(at("checking"), APP), "Checking for updates…");
  assert.equal(updateLine(at("up_to_date"), APP), "Appname is up to date.");
  assert.equal(updateLine(at("downloading", { percent: 42 }), APP), "Downloading the update… 42%");
  assert.equal(updateLine(at("ready"), APP), "A new build is ready. Restart to update, or it installs when you quit.");
  assert.equal(updateLine(at("available"), APP), "A newer build is out.");
  assert.equal(updateLine(at("available", { link_why: "This Mac can't install it itself." }), APP), "A newer build is out. This Mac can't install it itself.");
  assert.equal(updateLine(at("failed", { error: "The staged build isn't signed." }), APP), "The staged build isn't signed.");
  assert.equal(updateLine(at("failed"), APP), "The update didn't work.");
  assert.equal(updateLine(at("idle", { enabled: false, off: "This build doesn't update itself." }), APP), "This build doesn't update itself.");
  for (const s of STATES) assert.ok(updateLine(at(s, { error: "x" }), APP).length > 0, s);
});

test("the channel's name, the version line and the switch", () => {
  assert.equal(updateWords.channel("local"), "builds made on this Mac");
  assert.equal(updateWords.version(APP, "0.1.0", updateWords.channel("local")), "Appname 0.1.0 · builds made on this Mac");
  assert.equal(updateWords.autoCheckWhen("local"), "When the app opens, and every five minutes.");
  assert.equal(updateWords.autoCheckWhen("main"), "When the app opens, and every six hours.");
  assert.equal(updateWords.channel("main"), "main channel (every merged change)");
  assert.equal(updateWords.channel("stable"), "stable channel");
  assert.deepEqual(
    [updateWords.check, updateWords.restart, updateWords.reload, updateWords.autoCheck],
    ["Check for updates", "Restart to update", "Reload app", "Check for updates automatically"],
  );
});

test("Check for updates waits while checking or downloading, and stays off when updates are", () => {
  for (const s of STATES) assert.equal(canCheckForUpdates(at(s)), s !== "checking" && s !== "downloading", s);
  assert.equal(canCheckForUpdates(at("idle", { enabled: false, off: "Off." })), false);
});

test("About's actions call the client", async () => {
  const c = fake();
  await runUpdate(c, "check");
  await runUpdate(c, "restart");
  await runUpdate(c, "reload");
  await c.setAuto(false);
  assert.deepEqual(c.calls, ["check", "restart", "reload", "auto:false"]);
});

test("the palette's update commands", () => {
  const ids = (s?: UpdateStatus) => updateOffers(s).map((o) => o.label);
  assert.deepEqual(ids(undefined), ["Reload app"], "before the status arrives");
  assert.deepEqual(ids(at("idle")), ["Check for updates", "Reload app"]);
  assert.deepEqual(ids(at("checking")), ["Reload app"]);
  assert.deepEqual(ids(at("ready")), ["Check for updates", "Restart to update", "Reload app"]);
  assert.deepEqual(ids(at("failed")), ["Check for updates", "Reload app"]);
  assert.deepEqual(ids(at("idle", { enabled: false })), ["Reload app"]);
  assert.deepEqual(updateOffers(at("ready")).map((o) => o.action), ["check", "restart", "reload"]);
});

test("the rail's badge shows only when a build is ready", () => {
  for (const s of STATES) assert.equal(updateBadge(at(s)), s === "ready", s);
  assert.equal(updateBadge(undefined), false);
});

test("the client calls the shell's five commands and listens on its event", async () => {
  const calls: [string, unknown][] = [];
  const invoke = (async (cmd: string, args?: unknown) => { calls.push([cmd, args]); return base; }) as never;
  let heard: string | null = null;
  const listen = (async (event: string, h: (e: { payload: UpdateStatus }) => void) => { heard = event; h({ payload: at("ready") }); return () => {}; }) as never;
  const c = shellUpdates(invoke, listen);
  await c.status();
  await c.check();
  await c.restart();
  await c.setAuto(true);
  await c.reload();
  let got: UpdateState | null = null;
  await c.onStatus((s) => { got = s.state; });
  assert.deepEqual(calls, [["update_status", undefined], ["update_check", undefined], ["update_restart", undefined], ["update_auto_set", { on: true }], ["app_reload", undefined]]);
  assert.equal(heard, "sy:update");
  assert.equal(UPDATE_EVENT, "sy:update");
  assert.equal(got, "ready");
});

test("the browser's sample finds a ready build, then restarts up to date", async () => {
  const c = sampleUpdates(0);
  const seen: UpdateState[] = [];
  await c.onStatus((s) => seen.push(s.state));
  assert.equal((await c.status()).state, "idle");
  await c.check();
  await new Promise((r) => setTimeout(r, 5));
  assert.equal((await c.status()).state, "ready");
  await c.restart();
  assert.equal((await c.status()).state, "up_to_date");
  await c.setAuto(false);
  assert.equal((await c.status()).auto_check, false);
  assert.deepEqual(seen, ["checking", "ready", "up_to_date", "up_to_date"]);
});
