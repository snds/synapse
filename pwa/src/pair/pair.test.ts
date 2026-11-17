// The phone's side of pairing against the desktop's, byte for byte: `vector.json` is written by
// sy-hub's tests (the_phone_web_app_shares_this_test_vector) from the Rust code, and every step
// here must give the same bytes. Then a whole pairing against an in-memory relay.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  b64uDecode, b64uEncode, codeKeys, dh, entrySignedBytes, fromCode, join, keys, makeDeviceKeys, normalizeCode, offerKey,
  parseLink, phoneHello, phraseWords, readOffer, toDesktop, transcript, verifyEntry, type Entry, type Mailbox,
} from "./protocol.ts";

const v = JSON.parse(readFileSync(new URL("./vector.json", import.meta.url), "utf8"));

/** An X25519 key pair from a fixed secret, as the vector uses (PKCS #8 around the 32 bytes). */
async function fixedX25519(secret: Uint8Array): Promise<CryptoKeyPair> {
  const der = new Uint8Array([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x04, 0x22, 0x04, 0x20, ...secret]);
  const privateKey = await crypto.subtle.importKey("pkcs8", der, { name: "X25519" }, true, ["deriveBits"]);
  const jwk = await crypto.subtle.exportKey("jwk", privateKey);
  const publicKey = await crypto.subtle.importKey("jwk", { kty: "OKP", crv: "X25519", x: jwk.x }, { name: "X25519" }, true, []);
  return { privateKey, publicKey };
}

/** The relay's mailbox, in memory. */
function memory(): Mailbox & { seen: Uint8Array[] } {
  const boxes = new Map<string, Uint8Array[]>();
  const seen: Uint8Array[] = [];
  return {
    seen,
    async put(to, f) {
      seen.push(f);
      boxes.set(to, [...(boxes.get(to) ?? []), f]);
    },
    async take(me) {
      const f = boxes.get(me) ?? [];
      boxes.delete(me);
      return f;
    },
  };
}

test("a typed code reads like the desktop's, whatever its case and dash", () => {
  assert.equal(normalizeCode("7kqm-4xpd"), "7KQM4XPD");
  assert.equal(normalizeCode("7KQM 4XPD"), "7KQM4XPD");
  assert.equal(normalizeCode("OIL1-2345"), "0111" + "2345");
  assert.equal(normalizeCode("1234567"), null);
  assert.equal(normalizeCode("1234567U"), null);
});

test("the code's mailbox id and secret match the desktop's", async () => {
  const { id, psk } = await codeKeys(v.code);
  assert.equal(b64uEncode(id), v.codeId);
  assert.equal(b64uEncode(psk), v.codePsk);
});

test("the desktop's offer opens, and the hello, keys and words match byte for byte", async () => {
  const mb = memory();
  const { id } = await codeKeys(v.code);
  await mb.put(`pair-${v.codeId}-p`, new TextEncoder().encode(JSON.stringify({ t: "offer", v: 1, ...v.offer })));
  const ticket = await readOffer(await fromCode(v.code, v.relay), mb);
  assert.equal(b64uEncode(ticket.desktop!), v.desktopEphPub);
  assert.equal(ticket.name, v.offerName);
  assert.equal(b64uEncode(await offerKey(ticket.psk, id)).length, 43);

  const eph = await fixedX25519(b64uDecode(v.phoneEphSecret));
  const joining = await join(ticket, JSON.parse(v.helloBody), mb, { eph, nonce: b64uDecode(v.helloNonce) });
  assert.deepEqual(joining.words, v.words);
  const sent = JSON.parse(new TextDecoder().decode(mb.seen.at(-1)!));
  assert.deepEqual(sent, v.hello, "the hello is the desktop's byte for byte");
  // The keys, one by one.
  const mine = b64uDecode(v.hello.e);
  const k = await keys(ticket.psk, await dh(eph.privateKey, ticket.desktop!), await transcript(id, ticket.desktop!, mine));
  assert.equal(b64uEncode(k.hello), v.keys.hello);
  assert.equal(b64uEncode(k.welcome), v.keys.welcome);
  assert.deepEqual(phraseWords(k.phrase), v.words);

  // The desktop's welcome opens, and its entry's signature checks.
  await mb.put(`pair-${v.codeId}-p`, new TextEncoder().encode(JSON.stringify({ t: "welcome", v: 1, ...v.welcome })));
  const a = await joining.answer(mb);
  assert.ok(a && a.kind === "welcome");
  assert.equal(new TextDecoder().decode(entrySignedBytes(a.you)), v.entrySigned);
  assert.equal(a.you.scope, "phone");
  assert.equal(a.epoch, 3);
  const forged: Entry = { ...a.you, scope: "full" };
  assert.equal(await verifyEntry(forged, a.by.sign), false, "a changed entry fails its signature");
});

test("a QR link reads into the same ticket the desktop made", () => {
  const t = parseLink(v.link.url);
  assert.equal(t.relay, v.relay);
  assert.equal(t.name, "Voyager-2");
  assert.equal(t.id.length, 16);
  assert.equal(t.psk.length, 32);
  assert.throws(() => parseLink("https://relay.example/pair"), /isn't a pairing link/);
  assert.throws(() => parseLink("https://relay.example/pair#1.e30"), /damaged|malformed/);
});

test("a welcome sealed for another exchange doesn't open", async () => {
  const mb = memory();
  const t = parseLink(v.link.url);
  const keysP = await makeDeviceKeys();
  const joining = await join(t, await phoneHello(keysP), mb);
  await mb.put(`pair-${b64uEncode(t.id)}-p`, new TextEncoder().encode(JSON.stringify({ t: "welcome", v: 1, ...v.welcome })));
  await assert.rejects(() => joining.answer(mb), /doesn't open/);
  // Cancel tells the desktop.
  await joining.cancel(mb);
  assert.equal(JSON.parse(new TextDecoder().decode(mb.seen.at(-1)!)).t, "cancel");
  assert.equal(toDesktop(t.id), `pair-${b64uEncode(t.id)}-d`);
});

test("no private key or secret is in anything the phone sends", async () => {
  const mb = memory();
  const t = parseLink(v.link.url);
  const keysP = await makeDeviceKeys();
  await join(t, await phoneHello(keysP), mb);
  const sent = new TextDecoder().decode(mb.seen[0]);
  const priv = new Uint8Array(await crypto.subtle.exportKey("pkcs8", keysP.sign.privateKey)).slice(-32);
  for (const s of [b64uEncode(t.psk), b64uEncode(priv), "iPhone"]) assert.ok(!sent.includes(s));
});
