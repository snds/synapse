// Identities on this device (D210): the words for a row, which buttons it offers, looking again
// while a sign-in waits, the shell's commands, and the browser sample. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { connectLabel, removable, removeText, shellIdentities, sshWords, tokenWords, waitingForYou, type IdentitiesState } from "./identities.ts";
import { sampleIdentities } from "../mock/identities.ts";

const NOW = Date.UTC(2026, 10, 8, 12);

test("says where a token stands, never what it is", () => {
    assert.equal(tokenWords({ token: "none", expires_at: null, renews: false }), "Not connected on this device");
    assert.equal(tokenWords({ token: "kept", expires_at: null, renews: true }), "Connected, renews itself");
    assert.equal(tokenWords({ token: "kept", expires_at: NOW / 1000 + 3 * 86_400 + 60, renews: false }, NOW), "Connected, expires in 3 days");
    assert.equal(tokenWords({ token: "kept", expires_at: NOW / 1000 - 60, renews: false }, NOW), "Expired: reconnect it");
    assert.match(tokenWords({ token: "locked", expires_at: null, renews: false }), /confirm it's you/);
    assert.equal(sshWords("kept"), "SSH key kept here");
    assert.equal(sshWords("none"), null);
  });

test("offers Connect, Reconnect and Remove as the state allows", () => {
    assert.equal(connectLabel({ token: "none" }), "Connect");
    assert.equal(connectLabel({ token: "kept" }), "Reconnect");
    assert.equal(removable({ token: "none", ssh: "none" }), false);
    assert.equal(removable({ token: "none", ssh: "agent" }), true);
    assert.match(removeText({ id: "gh-personal", token: "kept", ssh: "kept" }), /its token and its SSH key.*rules don't change/);
  });

test("looks again while a sign-in waits for you", () => {
    const s = (attempt: IdentitiesState["identities"][number]["attempt"]): IdentitiesState => ({
      reach: "ready", reason: null, fix: null,
      identities: [{ id: "a", token: "none", expires_at: null, renews: false, ssh: "none", connect_by: "github-app", cannot_connect: null, attempt }],
    });
    assert.equal(waitingForYou(s({ state: "code", code: "X", page: "https://github.com/login/device", expires_at: 0 })), true);
    assert.equal(waitingForYou(s({ state: "done", account: "snds" })), false);
    assert.equal(waitingForYou(undefined), false);
  });

test("calls the shell's three commands", async () => {
    const calls: [string, unknown][] = [];
    const c = shellIdentities((async (cmd: string, args?: unknown) => {
      calls.push([cmd, args]);
      return {};
    }) as never);
    await c.state();
    await c.connect("gh-personal");
    await c.forget("gh-personal");
    assert.deepEqual(calls, [
      ["identities_state", undefined],
      ["identity_connect", { identity: "gh-personal" }],
      ["identity_forget", { identity: "gh-personal" }],
    ]);
  });

test("the browser sample connects and removes", async () => {
    const c = sampleIdentities(0);
    const a = await c.connect("gh-personal");
    assert.equal(a.state, "code");
    await new Promise((r) => setTimeout(r, 5));
    assert.equal((await c.state()).identities.find((i) => i.id === "gh-personal")?.token, "kept");
    const r = await c.forget("gh-personal");
    assert.equal(r.token, true);
    assert.equal((await c.state()).identities.find((i) => i.id === "gh-personal")?.token, "none");
  });
