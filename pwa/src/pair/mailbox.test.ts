// The phone's mailbox speaks the relay's pairing calls: what it sends and how it reads the answer.
import { test } from "node:test";
import assert from "node:assert/strict";
import { relayMailbox } from "./mailbox.ts";
import { b64Encode } from "./protocol.ts";

test("put and take use the relay's pairing calls", async () => {
  const seen: { url: string; body?: unknown }[] = [];
  const fake = (async (url: string, init?: RequestInit) => {
    seen.push({ url, body: init?.body });
    if (url.endsWith("/take")) return new Response(JSON.stringify([b64Encode(new Uint8Array([1, 2, 3]))]), { status: 200 });
    return new Response(JSON.stringify({ kept: true }), { status: 201 });
  }) as typeof fetch;
  const mb = relayMailbox("https://relay.example/", fake);
  await mb.put("pair-AAAAAAAAAAAAAAAAAAAAAA-d", new Uint8Array([9]));
  assert.equal(seen[0].url, "https://relay.example/v1/pair/pair-AAAAAAAAAAAAAAAAAAAAAA-d");
  assert.deepEqual([...(seen[0].body as Uint8Array)], [9]);
  const got = await mb.take("pair-AAAAAAAAAAAAAAAAAAAAAA-p");
  assert.equal(seen[1].url, "https://relay.example/v1/pair/pair-AAAAAAAAAAAAAAAAAAAAAA-p/take");
  assert.deepEqual([...got[0]], [1, 2, 3]);
});

test("a refusal is an error", async () => {
  const fake = (async () => new Response("{}", { status: 400 })) as unknown as typeof fetch;
  await assert.rejects(() => relayMailbox("https://r.example", fake).put("x", new Uint8Array()), /didn't take/);
});
