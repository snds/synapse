// Frames between the phone and the hubs (Stage L item L5.14): the same box as the desktop's
// `sy_hub::seal`, so the relay only ever holds sealed frames (LS12). A fresh X25519 key per frame;
// the frame key is HKDF-SHA256 over two key exchanges (ephemeral-to-receiver and
// sender-to-receiver), bound to both device ids; the body is XChaCha20-Poly1305 with the header as
// associated data.
//
// WebCrypto does the X25519 and the HKDF. It has no XChaCha20, so that one cipher comes from
// @noble/ciphers (audited, no dependencies). `vector.json`, written by sy-hub's tests, keeps the two
// sides byte for byte the same (phone.test.ts).
import { xchacha20poly1305 } from "@noble/ciphers/chacha.js";
import { b64Decode, b64Encode, dh, rawPublic } from "../pair/protocol.ts";

export const VERSION = 1;
const DOMAIN = "sy-hub-link-v1";
/** The largest frame, as the hub's `FRAME_MAX`. */
export const FRAME_MAX = 8 * 1024 * 1024;

const te = new TextEncoder();
const td = new TextDecoder();
const subtle = () => globalThis.crypto.subtle;

/** A sealed frame as it crosses: only the two device ids are readable. */
export type Wire = { v: number; from: string; to: string; eph: string; nonce: string; body: string };

function cat(...parts: Uint8Array[]): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let i = 0;
  for (const p of parts) {
    out.set(p, i);
    i += p.length;
  }
  return out;
}

// ---- A hub's link key from its ed25519 key: the birational map, u = (1 + y) / (1 - y) mod p.

const P = (1n << 255n) - 19n;

function modPow(b: bigint, e: bigint): bigint {
  let r = 1n;
  b %= P;
  while (e > 0n) {
    if (e & 1n) r = (r * b) % P;
    b = (b * b) % P;
    e >>= 1n;
  }
  return r;
}

/** A desktop's X25519 link key from its ed25519 public key (base64), as `seal::peer_public` makes it. */
export function peerPublic(ed25519B64: string): Uint8Array<ArrayBuffer> {
  const b = b64Decode(ed25519B64);
  if (b.length !== 32) throw new Error("an ed25519 public key is 32 bytes");
  let y = 0n;
  for (let i = 31; i >= 0; i--) y = (y << 8n) | BigInt(i === 31 ? b[i] & 0x7f : b[i]);
  if (y >= P) throw new Error("a device key is malformed");
  const den = (1n - y + P) % P;
  if (den === 0n) throw new Error("a device key is weak");
  let u = ((1n + y) * modPow(den, P - 2n)) % P;
  const out = new Uint8Array(32);
  for (let i = 0; i < 32; i++) {
    out[i] = Number(u & 0xffn);
    u >>= 8n;
  }
  return out;
}

/** An X25519 key pair from a raw 32-byte secret (PKCS #8 around it). */
export async function x25519FromSecret(secret: Uint8Array): Promise<CryptoKeyPair> {
  const der = cat(new Uint8Array([0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x04, 0x22, 0x04, 0x20]), secret);
  const privateKey = await subtle().importKey("pkcs8", der, { name: "X25519" }, true, ["deriveBits"]);
  const jwk = await subtle().exportKey("jwk", privateKey);
  const publicKey = await subtle().importKey("jwk", { kty: "OKP", crv: "X25519", x: jwk.x }, { name: "X25519" }, true, []);
  return { privateKey, publicKey };
}

async function frameKey(ephDh: Uint8Array, staticDh: Uint8Array, ephPub: Uint8Array, toPub: Uint8Array, from: string, to: string) {
  const ikm = await subtle().importKey("raw", cat(ephDh, staticDh), "HKDF", false, ["deriveBits"]);
  return new Uint8Array(
    await subtle().deriveBits({ name: "HKDF", hash: "SHA-256", salt: cat(ephPub, toPub), info: te.encode(`${DOMAIN}\0${from}\0${to}`) }, ikm, 256),
  );
}

/** The header the cipher authenticates: a JSON object in the hub's field order. */
const header = (w: Wire) => te.encode(JSON.stringify({ domain: DOMAIN, v: w.v, from: w.from, to: w.to, eph: w.eph, nonce: w.nonce }));

/**
 * Seals `plain` from this phone (`from`, holding its X25519 `link` key) for the hub `to`, whose
 * link key is `theirs`. `fixed` is for the shared test vector only; a real frame gets fresh ones.
 */
export async function seal(
  link: CryptoKeyPair,
  from: string,
  to: string,
  theirs: Uint8Array,
  plain: Uint8Array,
  fixed?: { eph: Uint8Array; nonce: Uint8Array },
): Promise<Uint8Array> {
  const eph = fixed ? await x25519FromSecret(fixed.eph) : ((await subtle().generateKey({ name: "X25519" }, true, ["deriveBits"])) as CryptoKeyPair);
  const nonce = fixed?.nonce ?? globalThis.crypto.getRandomValues(new Uint8Array(24));
  const ephPub = await rawPublic(eph.publicKey);
  const k = await frameKey(await dh(eph.privateKey, theirs), await dh(link.privateKey, theirs), ephPub, theirs, from, to);
  const w: Wire = { v: VERSION, from, to, eph: b64Encode(ephPub), nonce: b64Encode(nonce), body: "" };
  w.body = b64Encode(xchacha20poly1305(k, nonce, header(w)).encrypt(plain));
  k.fill(0);
  return te.encode(JSON.stringify(w));
}

/** Reads a frame's header without opening it. */
export function peek(frame: Uint8Array): { from: string; to: string } | null {
  if (frame.length > FRAME_MAX) return null;
  try {
    const w = JSON.parse(td.decode(frame)) as Wire;
    return typeof w.from === "string" && typeof w.to === "string" ? { from: w.from, to: w.to } : null;
  } catch {
    return null;
  }
}

/**
 * Opens a frame for this phone (`me`). `theirs` gives the sender's link key when the sender is a
 * trusted device. Returns the sender and the body.
 */
export async function open(
  link: CryptoKeyPair,
  me: string,
  frame: Uint8Array,
  theirs: (device: string) => Uint8Array | null,
): Promise<{ from: string; plain: Uint8Array }> {
  if (frame.length > FRAME_MAX) throw new Error("a frame is too large");
  let w: Wire;
  try {
    w = JSON.parse(td.decode(frame)) as Wire;
  } catch {
    throw new Error("not a frame");
  }
  const keys = Object.keys(w);
  if (keys.length !== 6 || !["v", "from", "to", "eph", "nonce", "body"].every((k) => keys.includes(k))) throw new Error("not a frame");
  if (w.v !== VERSION) throw new Error(`frame version ${w.v} isn't known here`);
  if (w.to !== me) throw new Error("a frame for another device");
  if (w.from === me) throw new Error("a frame can't come from this device");
  const sender = theirs(w.from);
  if (!sender) throw new Error(`${w.from}: not a trusted device`);
  const eph = b64Decode(w.eph);
  const nonce = b64Decode(w.nonce);
  if (eph.length !== 32) throw new Error("a frame's key is malformed");
  if (nonce.length !== 24) throw new Error("a frame's nonce is malformed");
  const mine = await rawPublic(link.publicKey);
  const k = await frameKey(await dh(link.privateKey, eph), await dh(link.privateKey, sender), eph, mine, w.from, w.to);
  try {
    const plain = xchacha20poly1305(k, nonce, header(w)).decrypt(b64Decode(w.body));
    return { from: w.from, plain };
  } catch {
    throw new Error("a frame doesn't open: changed, or not from its sender");
  } finally {
    k.fill(0);
  }
}

