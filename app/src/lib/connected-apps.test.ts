import assert from "node:assert/strict";
import { test } from "node:test";
import { warpcoreWords } from "./connected-apps.ts";

test("Connected apps says where Warpcore is, and that each works alone (G4)", () => {
  assert.equal(warpcoreWords({ here: true, remote: false }, "Brand").connected, true);
  assert.match(warpcoreWords({ here: false, remote: true }, "Brand").detail, /another computer/);
  assert.deepEqual(warpcoreWords({ here: false, remote: false }, "Brand"), { detail: "Not on this computer. Brand works on its own.", connected: false });
  assert.equal(warpcoreWords(undefined, "Brand").detail, "Looking…");
});
