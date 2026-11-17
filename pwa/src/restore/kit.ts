// The recovery kit, the phone's side (Stage L item L5.15; plan 18 §6.5, D259). The same kit as the
// desktop's `sy_hub::kit`, in the browser's own cryptography. `vector.json`, written by sy-hub's
// tests, keeps the two byte for byte the same (kit.test.ts).
//
// A kit is 24 words: 22 random bytes and a 2-byte checksum, one word per byte from the safety
// phrase's list. Its QR is a link to this page, `<relay>/restore#1.<kit>.<relay workspace>`; the
// part after `#` never reaches the relay. A phone restoring from it leaves a hello in the relay's
// pairing meeting place, sealed with a key from the kit, and the desktop that holds the kit signs
// it in as pairing does. The words never leave the phone: only what they seal does.
import words from "../pair/words.ts";
import {
  b64uDecode, b64uEncode, hkdf, openWith, random, sealWith, toDesktop, toJoiner, verifyEntry,
  type Entry, type HelloBody, type Mailbox, type RelayLink, type Sponsor,
} from "../pair/protocol.ts";

export const VERSION = 1;
export const WORDS = 24;
export const SEED = 22;
export const PAGE = "/restore";
const SALT = "sy-kit-v1";
const LABEL_CHECK = "sy-kit-v1 check";
const LABEL_BOX = "sy-kit-v1 box";
const LABEL_HELLO = "sy-kit-v1 hello";
const LABEL_WELCOME = "sy-kit-v1 welcome";

const te = new TextEncoder();
const td = new TextDecoder();
type Bytes = Uint8Array<ArrayBuffer>;

/** A kit: its 24 bytes, the seed then the checksum. */
export type Kit = { bytes: Bytes };
/** Where the workspace lives, as the kit's link says. */
export type Where = { relay: string | null; workspace: string | null };

async function checksum(seed: Uint8Array): Promise<Bytes> {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", new Uint8Array([...te.encode(LABEL_CHECK), ...seed])));
  return d.slice(0, 2);
}

async function fromBytes(b: Uint8Array): Promise<Kit> {
  if (b.length !== WORDS) throw new Error("A recovery kit has 24 words.");
  const c = await checksum(b.slice(0, SEED));
  if (c[0] !== b[SEED] || c[1] !== b[SEED + 1]) throw new Error("These words aren't a recovery kit. Check each word and their order.");
  return { bytes: new Uint8Array(b) };
}

/** Lower-case words of letters only: numbering, punctuation and line breaks drop out. */
export function tokens(text: string): string[] {
  return text.split(/[^A-Za-z]+/).filter(Boolean).map((t) => t.toLowerCase());
}

/** How many of the typed words are on a kit's list, for the count under the box. */
export function counted(text: string): number {
  return tokens(text).filter((t) => words.includes(t)).length;
}

/** A kit from its 24 words. Case, spaces, commas, line breaks and numbering don't matter. */
export async function fromWords(text: string): Promise<Kit> {
  const t = tokens(text);
  if (t.length !== WORDS) throw new Error(`A recovery kit has 24 words; this has ${t.length}.`);
  const b = new Uint8Array(WORDS);
  t.forEach((w, i) => {
    const at = words.indexOf(w);
    if (at < 0) throw new Error(`Word ${i + 1}, “${w}”, isn't on a recovery kit.`);
    b[i] = at;
  });
  return fromBytes(b);
}

export const kitWords = (k: Kit): string[] => [...k.bytes].map((b) => words[b]);
export const payload = (k: Kit): string => b64uEncode(k.bytes);

/**
 * A kit from anything that holds one: its link (the QR), the kit file the desktop saved, or the
 * 24 words. The link also says where the workspace lives.
 */
export async function parseKit(text: string): Promise<{ kit: Kit; where: Where }> {
  const marker = `${PAGE}#${VERSION}.`;
  const at = text.indexOf(marker);
  if (at >= 0) {
    const before = text.slice(0, at);
    const start = Math.max(...[" ", "\n", "\t", '"', "'", ">", "(", "<"].map((c) => before.lastIndexOf(c))) + 1;
    const relay = before.slice(start);
    const rest = text.slice(at + marker.length).match(/^[A-Za-z0-9_.-]*/)![0];
    const [p, w] = rest.split(".");
    const kit = await fromBytes(b64uDecode(p));
    let workspace: string | null = null;
    try {
      workspace = w ? td.decode(b64uDecode(w)) || null : null;
    } catch {
      workspace = null;
    }
    return { kit, where: { relay: /^https?:\/\//.test(relay) ? relay : null, workspace } };
  }
  // The 24 words in a row, anywhere: on a saved page they sit among others.
  const t = tokens(text.replace(/<[^>]*>/g, " "));
  const run: number[] = [];
  for (const w of t) {
    const i = words.indexOf(w);
    if (i < 0) {
      run.length = 0;
      continue;
    }
    run.push(i);
    if (run.length >= WORDS) {
      try {
        return { kit: await fromBytes(new Uint8Array(run.slice(-WORDS))), where: { relay: null, workspace: null } };
      } catch {
        // Not this run of 24: keep reading.
      }
    }
  }
  return { kit: await fromWords(text), where: { relay: null, workspace: null } };
}

const seed = (k: Kit) => k.bytes.slice(0, SEED);

/** The meeting-place id a phone restoring from this kit uses. */
export const boxId = (k: Kit): Promise<Bytes> => hkdf(te.encode(SALT), seed(k), LABEL_BOX, new Uint8Array(0), 16);

/** The keys the hello and the welcome are sealed with. */
export async function boxKeys(k: Kit): Promise<{ hello: Bytes; welcome: Bytes }> {
  const id = await boxId(k);
  return {
    hello: await hkdf(te.encode(SALT), seed(k), LABEL_HELLO, id, 32),
    welcome: await hkdf(te.encode(SALT), seed(k), LABEL_WELCOME, id, 32),
  };
}

/** The hello's bytes. `e` and `n` are random; given only for the shared test vector. */
export async function helloMsg(k: Kit, me: HelloBody, e: Uint8Array = random(32), n: Uint8Array = random(12)): Promise<Bytes> {
  const { hello } = await boxKeys(k);
  const b = await sealWith(hello, n, LABEL_HELLO, await boxId(k), te.encode(JSON.stringify(me)));
  return te.encode(JSON.stringify({ t: "hello", v: 1, e: b64uEncode(e), n: b64uEncode(n), b: b64uEncode(b) }));
}

/** Asks the desktop that holds the kit to sign this phone in. */
export async function restoreHello(k: Kit, me: HelloBody, mailbox: Mailbox): Promise<void> {
  await mailbox.put(toDesktop(await boxId(k)), await helloMsg(k, me));
}

/** The desktop's answer, checked: this phone's entry and who signed it. */
export type Restored = { you: Entry; by: Sponsor; roster: Entry[]; epoch: number; relayLink: RelayLink | null };

/** The desktop's answer when it has come; null while it hasn't. */
export async function restoreAnswer(k: Kit, me: HelloBody, mailbox: Mailbox): Promise<Restored | null> {
  const id = await boxId(k);
  const { welcome } = await boxKeys(k);
  for (const f of await mailbox.take(toJoiner(id))) {
    let m: { t?: string; v?: number; n?: string; b?: string };
    try {
      m = JSON.parse(td.decode(f));
    } catch {
      continue;
    }
    if (m.t !== "welcome" || m.v !== 1 || !m.n || !m.b) continue;
    const w = JSON.parse(td.decode(await openWith(welcome, b64uDecode(m.n), LABEL_WELCOME, id, b64uDecode(m.b)))) as {
      ok: boolean; by?: Sponsor; you?: Entry; roster?: Entry[]; epoch?: number; relay_link?: RelayLink | null;
    };
    if (!w.ok || !w.you || !w.by) throw new Error("The desktop didn't sign this phone in.");
    if (!(await verifyEntry(w.you, w.by.sign))) throw new Error("The desktop's signature doesn't match.");
    // Another phone restoring at the same moment gets its own answer; this one isn't for us.
    if (w.you.sign !== me.sign || w.you.scope !== "phone") continue;
    return { you: w.you, by: w.by, roster: w.roster ?? [], epoch: w.epoch ?? 0, relayLink: w.relay_link ?? null };
  }
  return null;
}

/** For tests: a kit from its seed. */
export async function fromSeed(s: Uint8Array): Promise<Kit> {
  const c = await checksum(s);
  return { bytes: new Uint8Array([...s, ...c]) };
}

