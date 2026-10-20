// Baton text as Markdown (F17): inline spans, the plain text, a lead sentence, and a next action
// split into steps by owner. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { lead, ownerKind, plain, spans, steps } from "./rich.ts";

test("inline Markdown becomes spans, and nothing else is read as markup", () => {
  assert.deepEqual(spans("**Sean:** install `Example.app` from [the roadmap](https://x.y/z#a) *now*."), [
    { kind: "strong", text: "Sean:" },
    { kind: "text", text: " install " },
    { kind: "code", text: "Example.app" },
    { kind: "text", text: " from " },
    { kind: "link", text: "the roadmap", href: "https://x.y/z#a" },
    { kind: "text", text: " " },
    { kind: "em", text: "now" },
    { kind: "text", text: "." },
  ]);
  assert.deepEqual(spans("a * b and snake_case_name <b>x</b>"), [{ kind: "text", text: "a * b and snake_case_name <b>x</b>" }], "no false emphasis, no HTML");
  assert.equal(plain("**Bold** and `code`"), "Bold and code");
});

test("a lead is the first sentence, never cut inside code or a link", () => {
  assert.deepEqual(lead("Built the scorecard. Then the rest."), { lead: "Built the scorecard.", rest: "Then the rest." });
  assert.deepEqual(lead("Ran `a. b` first. Done."), { lead: "Ran `a. b` first.", rest: "Done." });
  assert.equal(lead("See [x. y](https://a.b/c. d) here. More.").lead, "See [x. y](https://a.b/c. d) here.");
  const long = lead("word ".repeat(80).trim(), 50);
  assert.ok(long.lead.length <= 51 && long.lead.endsWith("…"), long.lead);
  assert.ok(long.rest.startsWith("word"));
});

test("a next action splits into steps by owner", () => {
  const text = "Three things. **Sean:** create the certificate; install the app. **Claude, once it exists:** sign it. **Sean's go** on Stage 4 waits.";
  assert.deepEqual(steps(text), [
    { text: "Three things." },
    { owner: "Sean", text: "create the certificate; install the app." },
    { owner: "Claude, once it exists", text: "sign it. **Sean's go** on Stage 4 waits." },
  ]);
  assert.deepEqual(steps("Just one thing."), [{ text: "Just one thing." }]);
  assert.deepEqual(steps(""), []);
  assert.equal(ownerKind("Sean", "Sean"), "you");
  assert.equal(ownerKind("Claude, once it exists", "Sean"), "agent");
  assert.equal(ownerKind("Apple", "Sean"), "other");
  assert.equal(ownerKind(undefined, "Sean"), "other");
});
