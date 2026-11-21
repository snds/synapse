import assert from "node:assert/strict";
import { test } from "node:test";
import type { TransportStatus } from "../../generated/TransportStatus.ts";
import { appStateWord, serverRow, readyUpdate, relayLine, relayMeta, relayNeedsYou, routeState, runByServiceApp, usageWords, type RelayState, type ServerApp } from "./sync-words.ts";

const t = (routes: TransportStatus["routes"], route: TransportStatus["routes"][number] | null): TransportStatus => ({
  device: "d", routes, relay: "home", head: 0,
  peers: [{ device: "d-2", route, sent_at: 10, heard: null, seen_at: null, read_through: 0, acked: 0, gap: false }],
});

test("a route is in use when a frame went by it, ready when set up, else off", () => {
  assert.equal(routeState("relay", t(["relay"], "relay")), "In use");
  assert.equal(routeState("relay", t(["relay"], null)), "Ready");
  assert.equal(routeState("direct", t(["relay"], "relay")), "Off");
  assert.equal(routeState("relay", undefined), "Off");
  assert.match(relayMeta("home"), /your home server/);
  assert.match(relayMeta("hosted"), /hosted by /);
});

const relay = (state: string, extra: Partial<RelayState> = {}): RelayState => ({
  kind: "home", url: "https://relay.example", workspace: "w", state, verified_at: null, about: null, usage: null, signin: [], updates: null,
  synced_at: null, down: [], error: null, hosted_url: null, ...extra,
});

test("linking is invisible unless security needs it (D270)", () => {
  assert.equal(relayLine(relay("linked", { verified_at: 1 }), 121), "Linked automatically. Verified 2 min ago.");
  assert.equal(relayNeedsYou(relay("linked")), false);
  assert.equal(relayNeedsYou(relay("unreachable")), false, "unreachable is retried, not asked");
  for (const s of ["needs-code", "needs-trusted-device", "relay-changed", "several"]) assert.equal(relayNeedsYou(relay(s)), true, s);
  assert.match(relayLine(relay("needs-trusted-device")), /trusted device/);
  assert.equal(relayLine(relay("none")), "No relay chosen.");
});

const app = (state: ServerApp["state"], extra: Partial<ServerApp> = {}): ServerApp => ({
  app: "warpcore", name: "Warpcore", state, version: "0.9.3", offered: null, previous: null, services: [], error: null, off: null, checked: null, ...extra,
});

test("the home server's apps: a state word each, and the one ready update", () => {
  assert.equal(appStateWord(app("available")), "Update ready");
  assert.equal(appStateWord(app("up_to_date")), "Up to date");
  assert.equal(appStateWord(app("not_installed")), "Available");
  assert.equal(appStateWord(app("rolled_back")), "Rolled back");
  assert.equal(readyUpdate([app("up_to_date"), app("available", { offered: "0.9.4" })])?.offered, "0.9.4");
  assert.equal(readyUpdate([app("available")]), undefined, "nothing offered, nothing to restart");
  assert.equal(usageWords({ bytes: 1_200_000, cap: 1_000_000_000 }), "1.2 MB of 1 GB");
});

test("the home server shows in the Devices list once a home relay is linked", () => {
  assert.equal(serverRow(relay("none")), null);
  assert.equal(serverRow(relay("linked", { kind: "hosted" })), null);
  const r = serverRow(relay("linked", { kind: "home", url: "http://10.42.1.162:18787", verified_at: 100 }), 160);
  assert.equal(r?.name, "Home server · 10.42.1.162:18787");
  assert.equal(r?.state, "Linked");
  assert.equal(r?.live, true);
  assert.equal(serverRow(relay("unreachable", { kind: "home", url: null }))?.state, "Not reached");
  assert.equal(serverRow(relay("needs-code", { kind: "home" }))?.state, "Needs you");
});

test("an app run by its own service app is only shown here (X15e)", () => {
  const warpcore = app("available", { offered: "0.1.0-main.20261121010203", managed: "service-app", link: "https://warpcore.example.com/?settings=updates", downloaded: true });
  assert.equal(runByServiceApp(warpcore), true);
  assert.equal(runByServiceApp(app("available", { offered: "1.0.0" })), false);
  assert.equal(appStateWord(warpcore), "Update ready");
  assert.equal(readyUpdate([warpcore])?.app, warpcore.app, "still the update that leads, with its own link");
});
