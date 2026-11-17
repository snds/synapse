// Step 4 of pairing through the passkey seam: a fake authenticator stands in for Face ID, since
// real passkeys need a real device (a device check for Sean).
import { test } from "node:test";
import assert from "node:assert/strict";
import { hasKeys, savePasskey, unlock, type Authenticator, type Vault } from "./passkey.ts";
import { makeDeviceKeys, rawPublic } from "./protocol.ts";

function vault(): Vault & { m: Map<string, unknown> } {
  const m = new Map<string, unknown>();
  return { m, get: async (k) => m.get(k), set: async (k, v) => void m.set(k, v) };
}

/** A passkey that gives a fixed PRF secret per credential, or none, and can be cancelled. */
function fake(opts: { prf: boolean }): Authenticator & { cancel: boolean; wrong: boolean } {
  const secret = crypto.getRandomValues(new Uint8Array(32));
  const a = {
    cancel: false,
    wrong: false,
    async create() {
      return { credential: new Uint8Array([1, 2, 3]), prf: opts.prf ? secret : null };
    },
    async get() {
      if (a.cancel) throw new Error("NotAllowedError");
      return { prf: opts.prf ? (a.wrong ? new Uint8Array(32) : secret) : null };
    },
  };
  return a;
}

const signs = async (k: CryptoKeyPair) => {
  const data = new TextEncoder().encode("approve");
  const sig = await crypto.subtle.sign({ name: "Ed25519" }, k.privateKey, data);
  return crypto.subtle.verify({ name: "Ed25519" }, k.publicKey, sig, data);
};

test("with PRF, the keys are stored sealed and one touch opens them", async () => {
  const v = vault();
  const auth = fake({ prf: true });
  const keys = await makeDeviceKeys();
  assert.equal(await savePasskey(auth, v, keys, "iPhone"), "wrapped");
  assert.ok(await hasKeys(v));
  const stored = v.m.get("device-keys") as Record<string, unknown>;
  assert.equal(stored.mode, "wrapped");
  assert.ok(!("keys" in stored), "no key is stored in the open");
  const back = await unlock(auth, v);
  assert.ok(await signs(back.sign));
  assert.equal(back.sign.privateKey.extractable, false, "the page can't read the key out");
  assert.deepEqual(await rawPublic(back.link.publicKey), await rawPublic(keys.link.publicKey));
});

test("a cancelled touch or the wrong passkey opens nothing", async () => {
  const v = vault();
  const auth = fake({ prf: true });
  await savePasskey(auth, v, await makeDeviceKeys(), "iPhone");
  auth.cancel = true;
  await assert.rejects(() => unlock(auth, v), /NotAllowedError/);
  auth.cancel = false;
  auth.wrong = true;
  await assert.rejects(() => unlock(auth, v), /doesn't open/);
});

test("without PRF the passkey gates keys the page can't read out", async () => {
  const v = vault();
  const auth = fake({ prf: false });
  assert.equal(await savePasskey(auth, v, await makeDeviceKeys(), "iPhone"), "gated");
  const back = await unlock(auth, v);
  assert.equal(back.sign.privateKey.extractable, false);
  assert.ok(await signs(back.sign));
  auth.cancel = true;
  await assert.rejects(() => unlock(auth, v));
});

test("an unpaired phone has nothing to unlock", async () => {
  await assert.rejects(() => unlock(fake({ prf: true }), vault()), /isn't paired/);
});
