// Pairing, the phone's side (Stage L item L5.13; plan 18 §6.5). The same protocol as the desktop's
// `sy_hub::pair`, in the browser's own cryptography (WebCrypto): X25519, HKDF-SHA256, AES-256-GCM,
// PBKDF2-SHA256 and Ed25519. `vector.json`, written by sy-hub's tests, keeps the two byte for byte
// the same (pair.test.ts).
//
// The phone never makes a pairing code: only a desktop does (LS13). It reads one, from the QR's
// link or typed, and answers it. Its own keys are made here and never leave it; the desktop signs
// the phone into the roster with a scoped key (see sessions, approve), never the fleet key (LS14).
import words from "./words.ts";

export const VERSION = 1;
/** PBKDF2-SHA256 rounds for the typed code: the desktop's `CODE_ITERS`. */
export const CODE_ITERS = 100_000;
/** How long a code works after it is made, in seconds. */
export const TTL_S = 120;
const ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LABEL_OFFER = "sy-pair-v1 offer";
const LABEL_HELLO = "sy-pair-v1 hello";
const LABEL_WELCOME = "sy-pair-v1 welcome";
const LABEL_PHRASE = "sy-pair-v1 phrase";
const CODE_SALT = "sy-pair-v1 code";

const te = new TextEncoder();
const td = new TextDecoder();
/** WebCrypto's buffers: a plain ArrayBuffer under each view, as its types ask. */
type Bytes = Uint8Array<ArrayBuffer>;

// ---- Bytes.

export function b64uEncode(b: Uint8Array): string {
  let s = "";
  for (const x of b) s += String.fromCharCode(x);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function b64uDecode(s: string): Bytes {
  const t = s.replace(/-/g, "+").replace(/_/g, "/");
  const bin = atob(t + "=".repeat((4 - (t.length % 4)) % 4));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function b64Encode(b: Uint8Array): string {
  let s = "";
  for (const x of b) s += String.fromCharCode(x);
  return btoa(s);
}

export function b64Decode(s: string): Bytes {
  return b64uDecode(s.replace(/\+/g, "-").replace(/\//g, "_"));
}

function cat(...parts: Uint8Array[]): Bytes {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let i = 0;
  for (const p of parts) {
    out.set(p, i);
    i += p.length;
  }
  return out;
}

function fixed(s: unknown, n: number, what: string): Bytes {
  if (typeof s !== "string") throw new Error(`${what} is malformed`);
  const b = b64uDecode(s);
  if (b.length !== n) throw new Error(`${what} is malformed`);
  return b;
}

const subtle = () => globalThis.crypto.subtle;

// ---- The cryptography, one function per function in sy_hub::pair.

/** A typed code in its plain form: eight characters, upper case, no dash; `O` reads as `0`, `I` and `L` as `1`. */
export function normalizeCode(code: string): string | null {
  const s = [...code.replace(/[-\s]/g, "").toUpperCase()]
    .map((c) => (c === "O" ? "0" : c === "I" || c === "L" ? "1" : c))
    .join("");
  return s.length === 8 && [...s].every((c) => ALPHABET.includes(c)) ? s : null;
}

/** A typed code's mailbox id and secret. */
export async function codeKeys(code: string): Promise<{ id: Bytes; psk: Bytes }> {
  const plain = normalizeCode(code);
  if (!plain) throw new Error("A code is eight letters and digits.");
  const key = await subtle().importKey("raw", te.encode(plain), "PBKDF2", false, ["deriveBits"]);
  const bits = new Uint8Array(
    await subtle().deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: te.encode(CODE_SALT), iterations: CODE_ITERS }, key, 48 * 8),
  );
  return { id: bits.slice(0, 16), psk: bits.slice(16) };
}

export async function hkdf(salt: Uint8Array, ikm: Uint8Array, label: string, ctx: Uint8Array, len: number): Promise<Bytes> {
  const key = await subtle().importKey("raw", cat(ikm), "HKDF", false, ["deriveBits"]);
  return new Uint8Array(
    await subtle().deriveBits({ name: "HKDF", hash: "SHA-256", salt: cat(salt), info: cat(te.encode(label), ctx) }, key, len * 8),
  );
}

export async function transcript(id: Uint8Array, desktop: Uint8Array, joiner: Uint8Array): Promise<Bytes> {
  return new Uint8Array(await subtle().digest("SHA-256", cat(te.encode("sy-pair-v1\0"), id, desktop, joiner)));
}

export type Keys = { hello: Bytes; welcome: Bytes; phrase: Bytes };

export async function keys(psk: Uint8Array, dh: Uint8Array, th: Uint8Array): Promise<Keys> {
  return {
    hello: await hkdf(psk, dh, LABEL_HELLO, th, 32),
    welcome: await hkdf(psk, dh, LABEL_WELCOME, th, 32),
    phrase: await hkdf(psk, dh, LABEL_PHRASE, th, 4),
  };
}

export const offerKey = (psk: Uint8Array, id: Uint8Array) => hkdf(te.encode("sy-pair-v1"), psk, LABEL_OFFER, id, 32);

/** The safety phrase: four words, one per byte. */
export const phraseWords = (p: Uint8Array): string[] => [...p].map((b) => words[b]);

async function aes(key: Uint8Array, usage: "encrypt" | "decrypt") {
  return subtle().importKey("raw", cat(key), "AES-GCM", false, [usage]);
}

export async function sealWith(key: Uint8Array, nonce: Uint8Array, label: string, id: Uint8Array, plain: Uint8Array): Promise<Bytes> {
  const k = await aes(key, "encrypt");
  return new Uint8Array(await subtle().encrypt({ name: "AES-GCM", iv: cat(nonce), additionalData: cat(te.encode(label), id) }, k, cat(plain)));
}

export async function openWith(key: Uint8Array, nonce: Uint8Array, label: string, id: Uint8Array, body: Uint8Array): Promise<Bytes> {
  const k = await aes(key, "decrypt");
  try {
    return new Uint8Array(await subtle().decrypt({ name: "AES-GCM", iv: cat(nonce), additionalData: cat(te.encode(label), id) }, k, cat(body)));
  } catch {
    throw new Error("A message doesn't open: another code, or changed on the way.");
  }
}

/** X25519 between our temporary secret and the desktop's public key. */
export async function dh(mine: CryptoKey, theirs: Uint8Array): Promise<Bytes> {
  const pub = await subtle().importKey("raw", cat(theirs), { name: "X25519" }, true, []);
  const out = new Uint8Array(await subtle().deriveBits({ name: "X25519", public: pub }, mine, 256));
  if (out.every((b) => b === 0)) throw new Error("The key exchange is degenerate.");
  return out;
}

export async function x25519Pair(): Promise<CryptoKeyPair> {
  return (await subtle().generateKey({ name: "X25519" }, true, ["deriveBits"])) as CryptoKeyPair;
}

export async function rawPublic(k: CryptoKey): Promise<Bytes> {
  return new Uint8Array(await subtle().exportKey("raw", k));
}

export const random = (n: number) => globalThis.crypto.getRandomValues(new Uint8Array(n));

// ---- What crosses, and what a QR or code holds.

export type Scope = "full" | "phone";

/** What the phone says about itself in its hello. Its keys are public halves, standard base64. */
export type HelloBody = { kind: Scope; name: string; device?: string; sign: string; link?: string };

/** A roster entry, as the desktop signs it (`sy_hub::roster::Entry`). */
export type Entry = {
  v: number; device: string; name: string; scope: Scope; key: string; sign: string; link?: string;
  by: string; by_key: string; at: number; sig: string;
};

export type Sponsor = { device: string; name: string; key: string; sign: string };

/** The bytes an entry's signature covers: a JSON array in a fixed order. */
export const entrySignedBytes = (e: Entry): Bytes =>
  te.encode(JSON.stringify(["sy-roster-v1", e.v, e.device, e.name, e.scope, e.key, e.sign, e.link ?? null, e.by, e.by_key, e.at]));

/** What the phone holds after reading a QR or a code. */
export type Ticket = {
  relay: string; id: Bytes; psk: Bytes;
  desktop: Bytes | null; name: string | null; workspace: string | null;
};

/** Reads a QR code's link: `<relay>/pair#1.<payload>`. */
export function parseLink(link: string): Ticket {
  const hash = link.includes("#") ? link.slice(link.indexOf("#") + 1) : "";
  if (!hash.startsWith("1.")) throw new Error("This isn't a pairing link.");
  let b: { r: string; i: string; k: string; s: string; n: string; w: string };
  try {
    b = JSON.parse(td.decode(b64uDecode(hash.slice(2))));
  } catch {
    throw new Error("This pairing link is damaged.");
  }
  return { relay: b.r, id: fixed(b.i, 16, "The link's id"), psk: fixed(b.s, 32, "The link's secret"), desktop: fixed(b.k, 32, "The link's key"), name: b.n, workspace: b.w };
}

export async function fromCode(code: string, relay: string): Promise<Ticket> {
  const { id, psk } = await codeKeys(code);
  return { relay: relay.replace(/\/+$/, ""), id, psk, desktop: null, name: null, workspace: null };
}

export const toDesktop = (id: Uint8Array) => `pair-${b64uEncode(id)}-d`;
export const toJoiner = (id: Uint8Array) => `pair-${b64uEncode(id)}-p`;

/** A store-and-forward mailbox on the relay (`sy_hub::links::Mailbox`). */
export interface Mailbox {
  put(to: string, frame: Uint8Array): Promise<void>;
  take(me: string): Promise<Uint8Array[]>;
}

type Msg =
  | { t: "offer"; v: number; n: string; b: string }
  | { t: "hello"; v: number; e: string; n: string; b: string }
  | { t: "welcome"; v: number; n: string; b: string }
  | { t: "cancel"; v: number };

const enc = (m: Msg) => te.encode(JSON.stringify(m));
function dec(f: Uint8Array): Msg | null {
  try {
    return JSON.parse(td.decode(f)) as Msg;
  } catch {
    return null;
  }
}

/** For a typed code: the desktop's sealed offer, opened. Fills in the desktop's key and names. */
export async function readOffer(t: Ticket, mailbox: Mailbox): Promise<Ticket> {
  if (t.desktop) return t;
  const key = await offerKey(t.psk, t.id);
  for (const f of await mailbox.take(toJoiner(t.id))) {
    const m = dec(f);
    if (m?.t !== "offer" || m.v !== VERSION) continue;
    try {
      const o = JSON.parse(td.decode(await openWith(key, b64uDecode(m.n), LABEL_OFFER, t.id, b64uDecode(m.b)))) as { k: string; n: string; w: string };
      return { ...t, desktop: fixed(o.k, 32, "The desktop's key"), name: o.n, workspace: o.w };
    } catch {
      // Another code's offer: keep looking.
    }
  }
  throw new Error("No desktop is showing this code. It may have expired.");
}

/** The answer from the desktop, checked. */
/** The pairing desktop's relay link (`sy_relay::link::LinkRecord`): where the phone signs in. No secret. */
export type RelayLink = { v: number; kind: string; urls: string[]; workspace: string; relay: string; linked_at: number };

export type Answer =
  | { kind: "welcome"; you: Entry; by: Sponsor; roster: Entry[]; epoch: number; relayLink: RelayLink | null }
  | { kind: "declined" };

/** One pairing on the phone, between its hello and the desktop's answer. */
export class Joining {
  readonly ticket: Ticket;
  /** The four words this side shows. */
  readonly words: string[];
  private readonly k: Keys;
  private readonly me: HelloBody;

  constructor(ticket: Ticket, words: string[], k: Keys, me: HelloBody) {
    this.ticket = ticket;
    this.words = words;
    this.k = k;
    this.me = me;
  }

  /** The desktop's answer when it has come; null while it hasn't. */
  async answer(mailbox: Mailbox): Promise<Answer | null> {
    for (const f of await mailbox.take(toJoiner(this.ticket.id))) {
      const m = dec(f);
      if (m?.t !== "welcome" || m.v !== VERSION) continue;
      const w = JSON.parse(td.decode(await openWith(this.k.welcome, b64uDecode(m.n), LABEL_WELCOME, this.ticket.id, b64uDecode(m.b)))) as {
        ok: boolean; by?: Sponsor; you?: Entry; roster?: Entry[]; epoch?: number; relay_link?: RelayLink;
      };
      if (!w.ok) return { kind: "declined" };
      if (!w.you || !w.by) throw new Error("The desktop's answer has no entry.");
      if (!(await verifyEntry(w.you, w.by.sign))) throw new Error("The desktop's signature doesn't match.");
      if (w.you.sign !== this.me.sign || w.you.scope !== this.me.kind || w.you.by !== w.by.device || w.you.by_key !== w.by.key) {
        throw new Error("The desktop's answer isn't for this phone.");
      }
      return { kind: "welcome", you: w.you, by: w.by, roster: w.roster ?? [], epoch: w.epoch ?? 0, relayLink: w.relay_link ?? null };
    }
    return null;
  }

  /** Gives up ("Words don't match"): tells the desktop. */
  async cancel(mailbox: Mailbox): Promise<void> {
    await mailbox.put(toDesktop(this.ticket.id), enc({ t: "cancel", v: VERSION }));
  }
}

/** Checks an entry's Ed25519 signature by the desktop's public key (standard base64). */
export async function verifyEntry(e: Entry, signB64: string): Promise<boolean> {
  try {
    const k = await subtle().importKey("raw", b64Decode(signB64), { name: "Ed25519" }, false, ["verify"]);
    return await subtle().verify({ name: "Ed25519" }, k, b64Decode(e.sig), entrySignedBytes(e));
  } catch {
    return false;
  }
}

/**
 * Answers a code: sends this phone's hello, sealed with the exchange's key. `eph` and `nonce` are
 * for the shared test vector only; a real pairing makes fresh ones.
 */
export async function join(t: Ticket, me: HelloBody, mailbox: Mailbox, fixedForTest?: { eph: CryptoKeyPair; nonce: Uint8Array }): Promise<Joining> {
  const ticket = await readOffer(t, mailbox);
  const desktop = ticket.desktop!;
  const eph = fixedForTest?.eph ?? (await x25519Pair());
  const mine = await rawPublic(eph.publicKey);
  const th = await transcript(ticket.id, desktop, mine);
  const k = await keys(ticket.psk, await dh(eph.privateKey, desktop), th);
  const nonce = fixedForTest?.nonce ?? random(12);
  const sealed = await sealWith(k.hello, nonce, LABEL_HELLO, ticket.id, te.encode(JSON.stringify(me)));
  await mailbox.put(toDesktop(ticket.id), enc({ t: "hello", v: VERSION, e: b64uEncode(mine), n: b64uEncode(nonce), b: b64uEncode(sealed) }));
  return new Joining(ticket, phraseWords(k.phrase), k, me);
}

/** This phone's own keys: Ed25519 to sign (approvals, L5.14), X25519 for what is sealed to it. */
export type DeviceKeys = { sign: CryptoKeyPair; link: CryptoKeyPair };

export async function makeDeviceKeys(): Promise<DeviceKeys> {
  // Extractable only so the passkey can wrap them (passkey.ts); they are stored wrapped or as
  // keys the page can't read out.
  const sign = (await subtle().generateKey({ name: "Ed25519" }, true, ["sign", "verify"])) as CryptoKeyPair;
  return { sign, link: await x25519Pair() };
}

/** The phone's hello: its name and public keys, nothing else. */
export async function phoneHello(keys: DeviceKeys, name = "iPhone"): Promise<HelloBody> {
  return {
    kind: "phone",
    name,
    sign: b64Encode(await rawPublic(keys.sign.publicKey)),
    link: b64Encode(await rawPublic(keys.link.publicKey)),
  };
}
