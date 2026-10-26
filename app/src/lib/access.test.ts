// Personas & access (D146): the words the section shows for the workspace's rules. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { bySeverity, ruleExtras, ruleSentence, tokenPlace, verdictText, type Finding, type Resolution } from "./access.ts";

test("a rule reads as a sentence, whatever fields it carries", () => {
  assert.equal(
    ruleSentence({ id: "R1", family: "claude", device: "*", repo_class: "personal", identity: "me", overridable: false }),
    "On any device, claude, in personal repos → me; never overridden.",
  );
  assert.equal(
    ruleSentence({ id: "R2", family: "*", device: "laptop", identity: "acme-me", mismatch: "flag", override_suppresses: "non-employer-repos-only" }),
    "On laptop, any app → acme-me; a mismatch is flagged; an override applies to non employer repos only.",
  );
  assert.equal(ruleSentence({ id: "R3" }), "On any device, any app → no identity.");
  assert.deepEqual(ruleExtras({ id: "R4", identity: "me", since: "2026-10-24", hosts: ["a"] }), [["since", "2026-10-24"], ["hosts", '["a"]']]);
});

const res = (extra: Partial<Resolution>): Resolution => ({
  repo: "pat/x", family: "*", verdict: "undetermined", reasons: [], device: null, repo_class: null, profile: null, rule: null,
  identity: null, account: null, host: null, author: null, credential: null, signed_in: false, invariants_hit: [], notice: null, grant: "none", ...extra,
});

test("each verdict has a headline, and none names a token", () => {
  assert.equal(verdictText(res({ verdict: "ready", identity: "me", account: "pat", host: "github.com" })), "me as pat on github.com");
  assert.equal(verdictText(res({ verdict: "not-signed-in", identity: "acme-me", account: "pat-acme" })), "acme-me, but pat-acme isn't signed in here");
  assert.equal(verdictText(res({ verdict: "refused", invariants_hit: ["I1"] })), "Refused by a wall (I1)");
  assert.match(verdictText(res({})), /don't decide/);
  assert.equal(tokenPlace({ login: "pat", host: "github.com", signed_in: true, active: true, token: "plain-file" }), "Token in a plain file");
});

test("findings sort most severe first and keep their order otherwise", () => {
  const f = (id: string, severity: Finding["severity"]): Finding => ({ id, severity, title: id, detail: "", fix: null });
  assert.deepEqual(bySeverity([f("a", "info"), f("b", "warn"), f("c", "high"), f("d", "warn")]).map((x) => x.id), ["c", "b", "d", "a"]);
});
