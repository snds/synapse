import { test } from "node:test";
import assert from "node:assert/strict";
import { confirmWords, gateLabel, whoLine } from "./overrides.ts";

test("gates read as plain words", () => {
  assert.equal(gateLabel("H25"), "employer-substance check");
  assert.equal(gateLabel("GATE"), "pre-push hold");
});

test("where names the device, surface and session", () => {
  assert.equal(whoLine({ device: "personal-mbp", surface: "claude-code/claude-desktop", session: "abc" }), "personal-mbp · claude-code/claude-desktop · session abc");
  assert.equal(whoLine({ device: "pc", surface: "terminal", session: null }), "pc · terminal");
});

test("how it was confirmed comes from the record, item by item", () => {
  assert.equal(confirmWords({ confirm: "code", mode: null, via: "prompt-hook" }), "You typed the confirm code in chat.");
  assert.match(confirmWords({ confirm: "host-prompt", mode: "default", via: "prompt-hook" }), /default mode/);
  assert.match(confirmWords({ confirm: null, mode: null, via: "prompt-hook" }), /predates/);
});
