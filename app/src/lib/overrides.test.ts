import { test } from "node:test";
import assert from "node:assert/strict";
import { eventWords, gateLabel, whoLine } from "./overrides.ts";

test("gates read as plain words", () => {
  assert.equal(gateLabel("H25"), "employer-substance check");
  assert.equal(gateLabel("GATE"), "pre-push hold");
});

test("who and where names the device, surface, session and how it was authorised", () => {
  assert.equal(
    whoLine({ device: "personal-mbp", surface: "claude-code/claude-desktop", session: "abc", via: "prompt-hook" }),
    "personal-mbp · claude-code/claude-desktop · session abc · typed in chat, allowed in the app",
  );
  assert.equal(whoLine({ device: "pc", surface: "terminal", session: null, via: "terminal" }), "pc · terminal · typed in a terminal");
});

test("a refused override reads as refused", () => {
  assert.equal(eventWords("refused").label, "Override refused");
  assert.equal(eventWords("bypass-refused").tone, "text-danger-text");
});
