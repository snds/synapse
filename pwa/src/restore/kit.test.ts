// The phone's side of the recovery kit against the desktop's, byte for byte: `vector.json` is
// written by sy-hub's tests (the_phone_web_app_shares_the_kits_test_vector) from the Rust code.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { b64uDecode, b64uEncode, type HelloBody, type Mailbox } from "../pair/protocol.ts";
import { boxId, boxKeys, counted, fromSeed, fromWords, helloMsg, kitWords, parseKit, payload, restoreHello } from "./kit.ts";

const v = JSON.parse(readFileSync(new URL("./vector.json", import.meta.url), "utf8"));
// In the order the desktop's HelloBody serializes it (the vector's JSON sorts its keys).
const me: HelloBody = { kind: v.me.kind, name: v.me.name, sign: v.me.sign, link: v.me.link };

test("the kit's words, code and keys are the desktop's", async () => {
  const k = await fromSeed(b64uDecode(v.seed));
  assert.deepEqual(kitWords(k), v.words);
  assert.equal(payload(k), v.payload);
  assert.equal(b64uEncode(await boxId(k)), v.box_id);
  const keys = await boxKeys(k);
  assert.equal(b64uEncode(keys.hello), v.hello_key);
  assert.equal(b64uEncode(keys.welcome), v.welcome_key);
  const hello = await helloMsg(k, me, new Uint8Array(32).fill(5), new Uint8Array(12).fill(6));
  assert.equal(new TextDecoder().decode(hello), v.hello);
});

test("the kit reads from its QR link, its words typed loosely, or its saved file", async () => {
  const fromLink = await parseKit(v.link);
  assert.equal(payload(fromLink.kit), v.payload);
  assert.equal(fromLink.where.relay, "https://relay.example");
  assert.equal(fromLink.where.workspace, "ws-0042");
  const typed = v.words.map((w: string, i: number) => `${i + 1}. ${w.toUpperCase()}`).join(",\n");
  assert.equal(payload(await fromWords(typed)), v.payload);
  const page = `<!doctype html><h1>Recovery kit</h1><p>Keep it like a passport.</p><ol>${v.words.map((w: string, i: number) => `<li><span>${String(i + 1).padStart(2, "0")}</span> ${w}</li>`).join("")}</ol>`;
  assert.equal(payload((await parseKit(page)).kit), v.payload);
  const file = `<meta name="sy-recovery-kit" content="${v.link}">`;
  assert.equal((await parseKit(file)).where.workspace, "ws-0042");
});

test("a wrong word, a missing word or two swapped words are refused", async () => {
  await assert.rejects(fromWords(v.words.slice(1).join(" ")), /24 words; this has 23/);
  const bad = [...v.words];
  bad[4] = "zebrafish";
  await assert.rejects(fromWords(bad.join(" ")), /Word 5/);
  const swapped = [...v.words];
  const j = swapped.findIndex((w: string) => w !== swapped[0]);
  [swapped[0], swapped[j]] = [swapped[j], swapped[0]];
  await assert.rejects(fromWords(swapped.join(" ")), /Check each word/);
  assert.equal(counted(`${v.words[0]}, ${v.words[1]} zebrafish`), 2);
});

test("only sealed bytes reach the relay: never a word or the kit's code", async () => {
  const k = await fromSeed(b64uDecode(v.seed));
  const sent: Uint8Array[] = [];
  const box: Mailbox = { async put(_to, f) { sent.push(f); }, async take() { return []; } };
  await restoreHello(k, me, box);
  const text = new TextDecoder().decode(sent[0]);
  assert.ok(!text.includes(v.payload));
  for (const w of v.words) assert.ok(!new RegExp(`\\b${w}\\b`).test(text), w);
});
