// The sign-in page's pieces (L5.16) against the desktop's, byte for byte: `vector.json` is written
// by sy-hub's tests (the_phone_web_app_shares_the_sign_in_test_vector); the kit's fleet key is
// checked against the recovery kit's vector. Then the kit check's signature, and the attempt limit.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { b64Decode, b64uDecode, b64uEncode, toDesktop, toJoiner } from "../pair/protocol.ts";
import { authMessage } from "../phone/relay.ts";
import { fromSeed } from "../restore/kit.ts";
import { FAILS, LOCK_MS, fail, left, lockedFor, type Store } from "./attempts.ts";
import { checkKit, fleetKey, Refused } from "./fleet.ts";
import { makeRequest, parseRequest, requestLink, ticketOf } from "./request.ts";

const v = JSON.parse(readFileSync(new URL("./vector.json", import.meta.url), "utf8"));
const kv = JSON.parse(readFileSync(new URL("../restore/vector.json", import.meta.url), "utf8"));
const te = new TextEncoder();

test("a sign-in request's link is the desktop's, both ways", () => {
  const r = makeRequest(v.relay, v.name, b64uDecode(v.id), b64uDecode(v.psk));
  assert.equal(requestLink(r), v.link);
  const back = parseRequest(`Scanned: ${v.link} `);
  assert.equal(back.relay, v.relay);
  assert.equal(b64uEncode(back.id), v.id);
  assert.equal(b64uEncode(back.psk), v.psk);
  assert.equal(back.name, "iPhone");
  // It waits where the desktop's offer lands: the meeting place's names are pairing's.
  assert.equal(toDesktop(back.id), v.to_desktop);
  assert.equal(toJoiner(back.id), v.to_joiner);
  const t = ticketOf(back);
  assert.equal(t.desktop, null);
  assert.equal(t.relay, v.relay);
});

test("a fresh request each time, and odd links are refused", () => {
  const a = makeRequest("https://relay.example/", "iPhone");
  const b = makeRequest("https://relay.example", "iPhone");
  assert.notEqual(b64uEncode(a.id), b64uEncode(b.id));
  assert.equal(a.relay, "https://relay.example");
  const link = (o: object) => `https://x/signin#1.${b64uEncode(te.encode(JSON.stringify(o)))}`;
  const id = v.id;
  const s = v.psk;
  for (const bad of [
    "https://x/pair#1.abc",
    "https://x/signin#1.!!!",
    link({ r: "ftp://x", i: id, s, n: "iPhone" }),
    link({ r: "https://x", i: id, s, n: "" }),
    link({ r: "https://x", i: id, s, n: "a\nb" }),
    link({ r: "https://x", i: "AAAA", s, n: "iPhone" }),
    link({ r: "https://x", i: id, s, n: "iPhone", extra: 1 }),
  ]) {
    assert.throws(() => parseRequest(bad), Error, bad);
  }
});

test("the kit's fleet key is the desktop's", async () => {
  const k = await fromSeed(b64uDecode(kv.seed));
  const fk = await fleetKey(k);
  assert.equal(fk.device, kv.fleet_device);
  assert.equal(fk.public, kv.fleet_public);
});

test("the kit check signs as the fleet key; a retired kit and a lock are told apart", async () => {
  const k = await fromSeed(b64uDecode(kv.seed));
  const seen: { url: string; headers: Record<string, string> }[] = [];
  let answer: { status: number; body: unknown } = { status: 200, body: { ok: true, workspace: "w-1" } };
  const fetcher = (async (url: string, init?: RequestInit) => {
    seen.push({ url, headers: (init?.headers as Record<string, string>) ?? {} });
    if (url.endsWith("/v1/challenge")) return new Response(JSON.stringify({ challenge: "ch-1", seconds: 60 }));
    return new Response(JSON.stringify(answer.body), { status: answer.status });
  }) as typeof fetch;
  assert.equal(await checkKit("https://relay.example/", k, null, fetcher), "w-1");
  const h = seen[1].headers;
  assert.equal(seen[1].url, "https://relay.example/v1/signin/kit");
  assert.equal(h["Sy-Device"], kv.fleet_device);
  assert.equal(h["Sy-Workspace"], undefined, "the words alone name no workspace");
  // The signature verifies with the fleet key's public half, over the relay's auth message.
  const pub = await crypto.subtle.importKey("raw", b64Decode(kv.fleet_public), { name: "Ed25519" }, false, ["verify"]);
  const msg = await authMessage("POST", "/v1/signin/kit", "", kv.fleet_device, "ch-1", new Uint8Array());
  assert.ok(await crypto.subtle.verify({ name: "Ed25519" }, pub, b64Decode(h["Sy-Signature"]), msg));
  // Named when the QR said where.
  await checkKit("https://relay.example", k, "w-1", fetcher);
  assert.equal(seen[3].headers["Sy-Workspace"], "w-1");
  // Refused, then locked.
  answer = { status: 401, body: { error: "This recovery kit doesn't open a workspace here: a newer kit replaced it." } };
  await assert.rejects(checkKit("https://relay.example", k, null, fetcher), (e: unknown) => e instanceof Refused && !e.locked && /newer kit/.test(e.message));
  answer = { status: 429, body: { error: "Sign-in is locked here for 15 more minutes after too many tries." } };
  await assert.rejects(checkKit("https://relay.example", k, null, fetcher), (e: unknown) => e instanceof Refused && e.locked);
  // The words never cross: only a device id and a signature.
  const all = JSON.stringify(seen);
  for (const w of kv.words) assert.ok(!new RegExp(`\\b${w}\\b`).test(all), w);
  assert.ok(!all.includes(kv.payload));
});

test("ten failures lock the page for fifteen minutes, then it opens", () => {
  let kept: number[] = [];
  const s: Store = { get: () => kept, set: (v) => { kept = v; } };
  const t0 = 1_000_000;
  for (let i = 0; i < FAILS - 1; i++) fail(s, t0 + i * 1000);
  assert.equal(lockedFor(s, t0 + 10_000), 0);
  assert.equal(left(s, t0 + 10_000), 1);
  fail(s, t0 + 20_000);
  assert.equal(lockedFor(s, t0 + 20_000), LOCK_MS);
  assert.equal(left(s, t0 + 20_000), 0);
  assert.ok(lockedFor(s, t0 + 20_000 + LOCK_MS - 1) > 0);
  assert.equal(lockedFor(s, t0 + 20_000 + LOCK_MS), 0);
  assert.equal(left(s, t0 + 20_000 + LOCK_MS + 1), FAILS);
  // Ten spread over more than the window don't lock.
  kept = [];
  for (let i = 0; i < FAILS; i++) fail(s, t0 + i * (LOCK_MS / 5));
  assert.equal(lockedFor(s, t0 + FAILS * (LOCK_MS / 5)), 0);
});
