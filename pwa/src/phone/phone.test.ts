// The phone's side of L5.14 against the hub's, byte for byte: `vector.json` is written by sy-hub's
// tests (tests::phone::the_phone_web_app_shares_this_test_vector). Then the checks the phone makes
// on its own (stream::accept's, LS12's "opened only here"), a whole round over an in-memory relay,
// and the relay's request signature.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { b64Decode, b64uDecode, type Entry } from "../pair/protocol.ts";
import { decide, decisionBytes, type PhoneAsk } from "./decide.ts";
import { authMessage, type RelayClient } from "./relay.ts";
import { open, peek, peerPublic, seal, x25519FromSecret } from "./seal.ts";
import { accept, family, signedBytes, type Sealed, type Trusted } from "./stream.ts";
import { round } from "./sync.ts";
import { alerts, apply, fresh, queue, sessions, up, waiting, type PhoneDown, type PhoneUp } from "./view.ts";

const v = JSON.parse(readFileSync(new URL("./vector.json", import.meta.url), "utf8"));
const te = new TextEncoder();
const td = new TextDecoder();

/** An ed25519 private key from a 32-byte seed (PKCS #8 around it). */
async function ed25519(seed: Uint8Array): Promise<CryptoKey> {
  const der = new Uint8Array([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20, ...seed]);
  return crypto.subtle.importKey("pkcs8", der, { name: "Ed25519" }, false, ["sign"]);
}

const phoneLink = () => x25519FromSecret(b64uDecode(v.phone.linkSecret));
const trusted = (): Map<string, Trusted> => new Map([[v.hub.key, { device: v.hub.device, sign: v.hub.sign, scope: "full" }]]);
const down = (): PhoneDown => JSON.parse(v.down.plain);

test("a desktop's link key is read from its ed25519 key, as the hub derives it", () => {
  assert.deepEqual(peerPublic(v.hub.sign), b64Decode(v.hub.link));
  assert.throws(() => peerPublic("AAAA"), /32 bytes/);
});

test("the hub's frame opens on the phone, and only there", async () => {
  const link = await phoneLink();
  const frame = te.encode(v.down.frame);
  assert.deepEqual(peek(frame), { from: v.hub.device, to: v.phone.device });
  const { from, plain } = await open(link, v.phone.device, frame, (d) => (d === v.hub.device ? peerPublic(v.hub.sign) : null));
  assert.equal(from, v.hub.device);
  assert.equal(td.decode(plain), v.down.plain);
  // Not from a trusted sender, changed on the way, or for another device: refused.
  await assert.rejects(() => open(link, v.phone.device, frame, () => null), /not a trusted device/);
  const w = JSON.parse(v.down.frame);
  const flipped = te.encode(JSON.stringify({ ...w, body: w.body.slice(0, 10) + (w.body[10] === "A" ? "B" : "A") + w.body.slice(11) }));
  await assert.rejects(() => open(link, v.phone.device, flipped, () => peerPublic(v.hub.sign)), /doesn't open/);
  const renamed = te.encode(JSON.stringify({ ...w, from: "d-other" }));
  await assert.rejects(() => open(link, v.phone.device, renamed, () => peerPublic(v.hub.sign)), /doesn't open/);
  await assert.rejects(() => open(link, "p-someone", frame, () => peerPublic(v.hub.sign)), /another device/);
  await assert.rejects(() => open(link, v.phone.device, te.encode(JSON.stringify({ ...w, extra: 1 })), () => peerPublic(v.hub.sign)), /not a frame/);
});

test("the phone's answer is signed and sealed byte for byte as the hub's tests make it", async () => {
  const sign = await ed25519(b64uDecode(v.phone.signSeed));
  const u = JSON.parse(v.up.plain) as PhoneUp;
  const d = u.decisions[0];
  const ask = JSON.parse(v.down.plain).asks[0] as PhoneAsk;
  const mine = await decide({ device: v.phone.device, key: v.phone.key, sign }, v.hub.device, ask, "approve", d.at);
  assert.equal(td.decode(decisionBytes(mine)), v.decisionSigned);
  assert.equal(mine.sig, v.decisionSig, "ed25519 signs the same bytes the same way");
  assert.deepEqual(mine, d);
  const frame = await seal(await phoneLink(), v.phone.device, v.hub.device, b64Decode(v.hub.link), te.encode(JSON.stringify(u)), {
    eph: b64uDecode(v.up.eph),
    nonce: b64uDecode(v.up.nonce),
  });
  assert.equal(td.decode(frame), v.up.frame);
  assert.equal(JSON.stringify(u), v.up.plain);
});

test("a batch counts only as stream::accept would count it", async () => {
  const s = down().batch as Sealed;
  assert.equal(td.decode(signedBytes(s)), v.batchSigned);
  assert.equal((await accept(trusted(), s, 3)).length, 3);
  await assert.rejects(() => accept(trusted(), s, 4), /a replay/);
  await assert.rejects(() => accept(trusted(), s, 2), /a gap/);
  await assert.rejects(() => accept(new Map(), s, 3), /isn't trusted/);
  const t = trusted();
  t.set(v.hub.key, { device: v.hub.device, sign: v.hub.sign, scope: "phone" });
  await assert.rejects(() => accept(t, s, 3), /may not send a stream/);
  t.set(v.hub.key, { device: "d-other", sign: v.hub.sign, scope: "full" });
  await assert.rejects(() => accept(t, s, 3), /isn't trusted for/);
  const changed = structuredClone(s);
  changed.events[0].what = "cc-1 began somewhere else";
  await assert.rejects(() => accept(trusted(), changed, 3), /signature doesn't match/);
  // A carried field outside the stream's typed facts would fail even signed: checked after the signature.
  assert.equal(family("lease-renewed"), "lease");
  assert.equal(family("lease-passed"), "handoff");
  assert.equal(family("paused"), "claim");
});

/** The relay, in memory: mailboxes by device. */
function memoryRelay(me: string, boxes: Map<string, Uint8Array[]>): RelayClient {
  return {
    async take() {
      const f = boxes.get(me) ?? [];
      boxes.delete(me);
      return f;
    },
    async leave(to, frame) {
      boxes.set(to, [...(boxes.get(to) ?? []), frame]);
    },
    async pushKey() {
      return "";
    },
    async subscribe() {},
  };
}

const hubEntry = (): Entry => ({
  v: 1, device: v.hub.device, name: "Voyager-2", scope: "full", key: v.hub.key, sign: v.hub.sign,
  by: v.hub.device, by_key: v.hub.key, at: 0, sig: "",
});

test("a round opens the hub's frame, shows its sessions and asks, and answers with the cursor and a decision", async () => {
  const link = await phoneLink();
  const sign = await ed25519(b64uDecode(v.phone.signSeed));
  const keys = { link, sign: { privateKey: sign, publicKey: sign } };
  const boxes = new Map<string, Uint8Array[]>([[v.phone.device, [te.encode(v.down.frame)]]]);
  // A hub's batch must start at the phone's cursor: this vector's starts after 3.
  let view = fresh({ device: v.phone.device, key: v.phone.key }, [hubEntry()]);
  view = { ...view, hubs: { [v.hub.device]: { device: v.hub.device, name: "", n: 0, cursor: 3, told: -1, at: 0, heard: 0, gap: false, sessions: [], asks: [], devices: [], events: [] } } };
  const r = await round(memoryRelay(v.phone.device, boxes), keys, view, true);
  assert.deepEqual(r.refused, []);
  assert.equal(r.got, 1);
  const h = r.view.hubs[v.hub.device];
  assert.equal(h.cursor, 6);
  assert.equal(h.name, "Voyager-2");
  assert.equal(sessions(r.view)[0].waits, true, "the session the ask came from waits on you");
  const asks = waiting(r.view);
  assert.equal(asks.length, 1);
  assert.match(alerts(r.view)[0].subject, /Approval waiting/);
  // The hub hears how far the phone read.
  const sent = boxes.get(v.hub.device)!;
  assert.equal(sent.length, 1);
  assert.deepEqual(peek(sent[0]), { from: v.phone.device, to: v.hub.device });
  await assert.rejects(() => open(link, v.phone.device, sent[0], () => peerPublic(v.hub.sign)), /another device/);
  // A decision queued goes in the next frame; nothing else waits.
  const d = await decide({ device: v.phone.device, key: v.phone.key, sign }, v.hub.device, asks[0], "decline");
  const q = up(queue(r.view, d), v.hub.device);
  assert.ok(q);
  assert.equal(q.up.decisions.length, 1);
  assert.equal(q.up.read, 6);
  assert.equal(waiting(queue(r.view, d)).length, 0, "an answered ask leaves the list at once");
  assert.equal(up(r.view, v.hub.device), null, "nothing new to say");
});

test("an older frame changes nothing, and a gap keeps the cursor", async () => {
  let view = fresh({ device: v.phone.device, key: v.phone.key }, [hubEntry()]);
  // The phone is at 0: this batch starts after 3, a gap. The rest of the frame still shows.
  const r = await apply(view, down());
  assert.equal(r.view.hubs[v.hub.device].gap, true);
  assert.equal(r.view.hubs[v.hub.device].cursor, 0);
  assert.equal(r.view.hubs[v.hub.device].asks.length, 1);
  view = r.view;
  const old = { ...down(), n: 9, asks: [] };
  assert.equal((await apply(view, old)).view, view);
  // From a device the phone doesn't trust.
  const r2 = await apply(fresh({ device: v.phone.device, key: v.phone.key }, []), down());
  assert.match(r2.refused[0], /isn't for this phone/);
});

test("the relay request signature covers the method, path, workspace, device, challenge and body", async () => {
  const m = td.decode(await authMessage("POST", "/v1/take", "ws1", "p-1", "c1", new Uint8Array()));
  assert.equal(m, "sy-relay-auth-v1\0POST\0/v1/take\0ws1\0p-1\0c1\0e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
});
