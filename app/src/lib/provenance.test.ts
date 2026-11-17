import assert from "node:assert/strict";
import { test } from "node:test";
import { canRevert, pinState, provenanceRows, type Provenance } from "./provenance.ts";

const tdd: Provenance = {
  source: "obra-superpowers",
  item: "skills/test-driven-development",
  name: "test-driven-development",
  kind: "skill",
  mode: "copy",
  path: "skills/engineering/test-driven-development",
  location: "obra/superpowers",
  connected: true,
  commit: "a3f9c21e0d4b5a6978877665544332211aabbccd",
  hash: "sha256:7c1e000000000000000000000000000000000000000000000000000000094b2",
  licence: "MIT",
  adopted: "2026-11-17",
  pin: { state: "matches" },
  change: { id: "sy-801-adopt-test-driven-development", ts: "2026-11-17T10:00:00Z", origin: "adopt" },
};

test("an adopted item says where it came from", () => {
  assert.deepEqual(provenanceRows(tdd), [
    { label: "Source", value: "obra-superpowers · obra/superpowers" },
    { label: "Pinned to", value: "a3f9c21 · sha256 7c1e…94b2" },
    { label: "Licence", value: "MIT" },
    { label: "Adopted", value: "2026-11-17" },
    { label: "Copy", value: "Matches its pin" },
    { label: "Change record", value: "sy-801-adopt-test-driven-development" },
  ]);
  assert.ok(canRevert(tdd));
});

test("a combined item names what it came from, and a disconnected source says so", () => {
  const both: Provenance = {
    ...tdd,
    connected: false,
    location: undefined,
    commit: undefined,
    version: "ov-3",
    combined_from: [
      { item: { source: "obra-superpowers", path: "skills/tdd" } },
      { item: { source: "vault", path: "03-skills/tdd" } },
    ],
    pin: { state: "differs", found: "sha256:00" },
    change: { id: "sy-9", closed: { verdict: "regressed", ts: "2026-11-18T09:00:00Z", by: "owner" } },
  };
  const rows = provenanceRows(both);
  assert.deepEqual(rows[0], { label: "Source", value: "obra-superpowers · disconnected" });
  assert.deepEqual(rows[1], { label: "Combined from", value: "obra-superpowers/skills/tdd, vault/03-skills/tdd" });
  assert.equal(rows[2].value, "version ov-3 · sha256 7c1e…94b2");
  assert.deepEqual(rows[4], { label: "Combined", value: "2026-11-17" });
  assert.equal(rows[5].value, "Edited since");
  assert.equal(rows[6].value, "sy-9 · closed 2026-11-18");
  assert.equal(canRevert(both), false);
  assert.equal(pinState({ state: "linked" }), "Read in place");
});
