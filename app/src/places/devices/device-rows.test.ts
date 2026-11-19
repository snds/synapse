import assert from "node:assert/strict";
import { test } from "node:test";
import { canWords, deviceRows, fingerprint, pairedWords, type DevicesAnswer } from "./device-rows.ts";

const NOW = 1_800_000_000;

const answer: DevicesAnswer = {
  devices: [
    { device: "d-mac", name: "Voyager-2", scope: "full", key: "d-mac-7f3ac210", removed: false, this: true, added_at: null, added_by: null },
    { device: "d-pc", name: "Windows PC", scope: "full", key: "d-pc-00000001", removed: true, this: false, added_at: NOW - 900_000, added_by: "d-mac" },
    { device: "d-pc", name: "Windows PC", scope: "full", key: "d-pc-0000abcd", removed: false, this: false, added_at: NOW - 3600, added_by: "d-mac" },
    { device: "p-1", name: "iPhone", scope: "phone", key: "p-1-11112222", removed: false, this: false, added_at: NOW - 60, added_by: "d-mac" },
    { device: "d-old", name: "Old laptop", scope: "full", key: "d-old-33334444", removed: true, this: false, added_at: null, added_by: null },
  ],
  joins: [],
  peers: [{ device: "d-pc", route: null, sent_at: null, heard: null, seen_at: NOW - 3 * 3600, read_through: 0, acked: 0, gap: false }],
  relay_pending: [],
};

test("each trusted device shows once, this one first; removed keys don't show", () => {
  const rows = deviceRows(answer, NOW);
  assert.deepEqual(rows.map((r) => r.name), ["Voyager-2 · this computer", "iPhone", "Windows PC"]);
  assert.equal(rows[0].deviceName, "Voyager-2");
  const pc = rows.find((r) => r.device === "d-pc")!;
  assert.equal(pc.key, "d-pc-0000abcd", "the new key after pairing again");
  assert.equal(pc.lastSync, "3 h ago");
  assert.equal(pc.state, "synced");
  assert.equal(pc.addedBy, "Voyager-2");
});

test("a phone's key says it is limited", () => {
  const phone = deviceRows(answer, NOW).find((r) => r.scope === "phone")!;
  assert.equal(phone.keyWords, "Phone key, limited");
  assert.equal(phone.state, "new");
  assert.equal(canWords("phone"), "See live sessions, approve or decline");
});

test("a desktop not heard from in a day is asleep", () => {
  const rows = deviceRows({ ...answer, peers: [{ ...answer.peers[0], seen_at: NOW - 2 * 86_400 }] }, NOW);
  assert.equal(rows.find((r) => r.device === "d-pc")!.state, "asleep");
});

test("fingerprints and the paired line", () => {
  assert.equal(fingerprint("d-mac-7f3ac210"), "7F3A-C210");
  const pc = deviceRows(answer, NOW).find((r) => r.device === "d-pc")!;
  assert.match(pairedWords(pc), /^\d{4}-\d{2}-\d{2}, by Voyager-2$/);
});

test("a phone's last sync is when this desktop last sent it its view (L5.19)", () => {
  const rows = deviceRows({ ...answer, phones_sent: { "p-1": NOW - 120 } }, NOW);
  const phone = rows.find((r) => r.device === "p-1")!;
  assert.equal(phone.lastSync, "2 min ago");
  assert.equal(phone.state, "synced");
  assert.equal(deviceRows(answer, NOW).find((r) => r.device === "p-1")!.lastSync, "Not yet");
});

test("this device is named once, by its name and where it is, like the design's \"Voyager-2 · this Mac\"", () => {
  const mac = deviceRows(answer, NOW, { device: "Sample Mac", system: "macos" })[0];
  assert.equal(mac.name, "Voyager-2 · this Mac", "the roster's name wins over the system's");
  assert.equal(deviceRows(answer, NOW, { system: "windows" })[0].name, "Voyager-2 · this PC");
  // With no name in the roster, the name the system gives it; never "This desktop · this device" as it read before.
  const unnamed = { ...answer, devices: answer.devices.map((d) => (d.this ? { ...d, name: null } : d)) };
  assert.equal(deviceRows(unnamed, NOW, { device: "Sean's MacBook Pro", system: "macos" })[0].name, "Sean's MacBook Pro · this Mac");
  assert.equal(deviceRows(unnamed, NOW)[0].name, "This desktop · this computer");
});

test("this device's last sync is its latest exchange with another device; its state says if it has synced", () => {
  const here = deviceRows({ ...answer, phones_sent: { "p-1": NOW - 120 } }, NOW)[0];
  assert.equal(here.lastSync, "2 min ago", "the view it last sent a phone, newer than the PC's frame");
  assert.equal(here.state, "synced");
  assert.equal(deviceRows(answer, NOW)[0].lastSync, "3 h ago");
  // Heard from no one: it hasn't synced yet. Long ago is still synced: this device is never asleep.
  const alone = deviceRows({ ...answer, peers: [] }, NOW)[0];
  assert.equal(alone.lastSync, "Not yet");
  assert.equal(alone.state, "new");
  assert.equal(deviceRows({ ...answer, peers: [{ ...answer.peers[0], seen_at: NOW - 3 * 86_400 }] }, NOW)[0].state, "synced");
});
