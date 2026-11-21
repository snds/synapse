// The agent sign-in dialog's words (D274, L6.13): the step's number and title as SY-96 to SY-99,
// SY-105, SY-106 and SY-107 draw them, the check's three lines, and a Settings row. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { SigninFacts } from "../generated/SigninFacts.ts";
import type { SigninFlow } from "../generated/SigninFlow.ts";
import { checkLines, overline, signinRowMeta, signsIn, stepNumber, titleOf, waiting } from "./signin.ts";

const facts: SigninFacts = {
  kind: "codex", label: "Codex CLI", account: "Your ChatGPT plan, or an OpenAI API key", signs_in_at: "chatgpt.com, in your browser",
  method: "browser", command: "codex login", answers_go_to: "OpenAI", writes_with: "Codex's default model",
  install: "npm install -g @openai/codex", download: "developers.openai.com/codex/cli",
};
const at = (step: Record<string, unknown>): SigninFlow => ({ id: "f", account: "codex@personal", facts, ...step }) as SigninFlow;

test("the four steps are numbered and titled as drawn", () => {
  assert.equal(overline(at({ step: "ready" })), "Connect // Codex CLI · 1 of 4");
  assert.equal(titleOf(at({ step: "ready" })), "Sign in to Codex CLI");
  assert.equal(titleOf(at({ step: "browser", url: null })), "Finish signing in");
  assert.equal(stepNumber(at({ step: "browser", url: null })), 2);
  assert.equal(titleOf(at({ step: "checking", signed_in: "passed", runs: "running", writes: "waiting" })), "Checking Codex CLI");
  assert.equal(overline(at({ step: "connected", signed_in_as: null })), "Connect // Codex CLI · 4 of 4");
  assert.equal(titleOf(at({ step: "connected", signed_in_as: null })), "Codex CLI is connected");
});

test("a device code, a missing app and a failed sign-in", () => {
  assert.equal(titleOf(at({ step: "code", code: "WDJB-MJHT", url: "https://github.com/login/device", expires_in_s: 900 })), "Enter the code on GitHub");
  assert.equal(overline(at({ step: "not-installed" })), "Connect // Codex CLI", "SY-106 is outside the four steps");
  assert.equal(titleOf(at({ step: "not-installed" })), "Codex CLI isn't on this computer");
  assert.equal(titleOf(at({ step: "failed", why: "x" })), "Codex CLI isn't connected yet");
  assert.equal(stepNumber(at({ step: "failed", why: "x" })), 2, "SY-107 stays at step 2");
});

test("the dialog keeps asking only while the service works on it", () => {
  assert.equal(waiting(at({ step: "browser", url: null })), true);
  assert.equal(waiting(at({ step: "checking", signed_in: "passed", runs: "passed", writes: "running" })), true);
  for (const step of ["ready", "not-installed", "connected", "failed", "cancelled"]) assert.equal(waiting(at({ step, signed_in_as: null, why: "" })), false, step);
});

test("the check's three lines follow the service's marks", () => {
  assert.deepEqual(checkLines(at({ step: "checking", signed_in: "passed", runs: "running", writes: "waiting" })), [
    { title: "Signed in", status: "done" },
    { title: "Runs without a window", status: "current" },
    { title: "Writes a test suggestion", status: "upcoming" },
  ]);
  assert.deepEqual(checkLines(at({ step: "ready" })), []);
});

test("a Settings row says who it's signed in as, or what it needs", () => {
  assert.equal(signinRowMeta({ facts, found: "/usr/local/bin/codex", accounts: [{ id: "codex@personal", signed_in_as: "Your ChatGPT plan" }] }), "Your ChatGPT plan · writes with Codex's default model");
  assert.equal(signinRowMeta({ facts, found: null, accounts: [] }), "Not installed");
  assert.equal(signinRowMeta({ facts, found: "/usr/local/bin/codex", accounts: [] }), facts.account);
  assert.equal(signsIn("cursor-cli"), "cursor-cli");
  assert.equal(signsIn("windsurf"), null);
});
