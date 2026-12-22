import { test } from "node:test";
import assert from "node:assert/strict";
import { needKey, nextNeed, reconnectWords } from "./reconnect.ts";

const need = (identity: string, since: number) => ({ identity, service: "linear", reason: "no token", since });

test("shows the oldest need that wasn't put off", () => {
    const needs = [need("b", 20), need("a", 10)];
    assert.equal(nextNeed(needs, new Set())?.identity, "a");
    assert.equal(nextNeed(needs, new Set([needKey(needs[1])]))?.identity, "b");
    assert.equal(nextNeed(needs, new Set(needs.map(needKey))), null);
    assert.equal(nextNeed(undefined, new Set()), null);
  });
test("asks again when the same identity needs a sign-in later", () => {
    const putOff = new Set([needKey(need("a", 10))]);
    assert.equal(nextNeed([need("a", 99)], putOff)?.identity, "a");
  });
test("names the service and says the browser opens", () => {
    const w = reconnectWords({ service: "linear", identity: "linear-personal" });
    assert.equal(w.title, "Reconnect Linear");
    assert.match(w.body, /sign-in page in your browser/);
  });

