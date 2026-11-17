// Step 4 of pairing (plan 18 §6.5): save a passkey, so every later visit is one Face ID or
// fingerprint touch that unlocks the phone's stored device key.
//
// - **Wrapped**, where the passkey supports WebAuthn's PRF extension: the passkey gives a secret
//   only on a touch; the device keys are sealed with a key made from it (HKDF, AES-256-GCM), and
//   only the sealed bytes are stored.
// - **Gated**, where it doesn't (an open question in §6.5 for some password managers): the keys are
//   stored as keys the page can't read out (non-extractable), and the app asks for a passkey touch
//   before it uses them.
//
// The passkey itself is behind the `Authenticator` seam: tests use a fake; the real one is
// `webAuthn()`. Real passkeys need a real device, so that part is a device check for Sean.
import { b64uDecode, b64uEncode, type DeviceKeys } from "./protocol.ts";

/** What the passkey does for us. */
export interface Authenticator {
  /** Makes a passkey for this phone. `prf` is its PRF output for our salt, when it has one. */
  create(user: Uint8Array, name: string, salt: Uint8Array): Promise<{ credential: Uint8Array; prf: Uint8Array | null }>;
  /** Asks for a touch on that passkey. Throws when the person cancels or it fails. */
  get(credential: Uint8Array, salt: Uint8Array): Promise<{ prf: Uint8Array | null }>;
}

/** Where the phone keeps things between visits (IndexedDB in the browser). */
export interface Vault {
  get(key: string): Promise<unknown>;
  set(key: string, value: unknown): Promise<void>;
}

const SALT = new TextEncoder().encode("sy-pwa-device-key-v1");
const SLOT = "device-keys";
const subtle = () => globalThis.crypto.subtle;

type Stored =
  | { mode: "wrapped"; credential: Uint8Array; iv: Uint8Array; sealed: Uint8Array; pub: { sign: Uint8Array; link: Uint8Array } }
  | { mode: "gated"; credential: Uint8Array; keys: DeviceKeys };

async function wrapKey(prf: Uint8Array): Promise<CryptoKey> {
  const base = await subtle().importKey("raw", new Uint8Array(prf), "HKDF", false, ["deriveKey"]);
  return subtle().deriveKey(
    { name: "HKDF", hash: "SHA-256", salt: SALT, info: new TextEncoder().encode("wrap") },
    base,
    { name: "AES-GCM", length: 256 },
    false,
    ["encrypt", "decrypt"],
  );
}

async function pkcs8(k: CryptoKey): Promise<Uint8Array> {
  return new Uint8Array(await subtle().exportKey("pkcs8", k));
}

async function raw(k: CryptoKey): Promise<Uint8Array<ArrayBuffer>> {
  return new Uint8Array(await subtle().exportKey("raw", k));
}

/** The keys again, as keys the page can't read out. */
async function sealedAway(sign: Uint8Array, link: Uint8Array, pub: { sign: Uint8Array; link: Uint8Array }): Promise<DeviceKeys> {
  const imp = (b: Uint8Array, alg: string, use: KeyUsage[]) => subtle().importKey("pkcs8", new Uint8Array(b), { name: alg }, false, use);
  const pubImp = (b: Uint8Array, alg: string, use: KeyUsage[]) => subtle().importKey("raw", new Uint8Array(b), { name: alg }, true, use);
  return {
    sign: { privateKey: await imp(sign, "Ed25519", ["sign"]), publicKey: await pubImp(pub.sign, "Ed25519", ["verify"]) },
    link: { privateKey: await imp(link, "X25519", ["deriveBits"]), publicKey: await pubImp(pub.link, "X25519", []) },
  };
}

/** Saves a passkey and stores the device keys behind it. Returns how they are kept. */
export async function savePasskey(auth: Authenticator, vault: Vault, keys: DeviceKeys, name: string): Promise<"wrapped" | "gated"> {
  const user = globalThis.crypto.getRandomValues(new Uint8Array(16));
  const { credential, prf } = await auth.create(user, name, SALT);
  const sign = await pkcs8(keys.sign.privateKey);
  const link = await pkcs8(keys.link.privateKey);
  const pub = { sign: await raw(keys.sign.publicKey), link: await raw(keys.link.publicKey) };
  if (prf) {
    const iv = globalThis.crypto.getRandomValues(new Uint8Array(12));
    const plain = new TextEncoder().encode(JSON.stringify({ sign: b64uEncode(sign), link: b64uEncode(link) }));
    const sealed = new Uint8Array(await subtle().encrypt({ name: "AES-GCM", iv }, await wrapKey(prf), plain));
    plain.fill(0);
    await vault.set(SLOT, { mode: "wrapped", credential, iv, sealed, pub } satisfies Stored);
    return "wrapped";
  }
  await vault.set(SLOT, { mode: "gated", credential, keys: await sealedAway(sign, link, pub) } satisfies Stored);
  return "gated";
}

/** Whether this phone has saved its keys. */
export async function hasKeys(vault: Vault): Promise<boolean> {
  return (await vault.get(SLOT)) != null;
}

/** One touch: the passkey, then the device keys. Throws when the touch fails or is cancelled. */
export async function unlock(auth: Authenticator, vault: Vault): Promise<DeviceKeys> {
  const s = (await vault.get(SLOT)) as Stored | undefined;
  if (!s) throw new Error("This phone isn't paired.");
  const { prf } = await auth.get(s.credential, SALT);
  if (s.mode === "gated") return s.keys;
  if (!prf) throw new Error("The passkey gave no key.");
  let plain: Uint8Array;
  try {
    plain = new Uint8Array(await subtle().decrypt({ name: "AES-GCM", iv: new Uint8Array(s.iv) }, await wrapKey(prf), new Uint8Array(s.sealed)));
  } catch {
    throw new Error("That passkey doesn't open this phone's keys.");
  }
  const j = JSON.parse(new TextDecoder().decode(plain)) as { sign: string; link: string };
  plain.fill(0);
  return sealedAway(b64uDecode(j.sign), b64uDecode(j.link), s.pub);
}

/** The browser's WebAuthn, with the PRF extension asked for. Needs a real device. */
export function webAuthn(rpName = "Synapse"): Authenticator {
  const prfOf = (c: PublicKeyCredential | null): Uint8Array | null => {
    const r = c?.getClientExtensionResults() as { prf?: { results?: { first?: ArrayBuffer } } } | undefined;
    const first = r?.prf?.results?.first;
    return first ? new Uint8Array(first) : null;
  };
  return {
    async create(user, name, salt) {
      const c = (await navigator.credentials.create({
        publicKey: {
          rp: { name: rpName },
          user: { id: new Uint8Array(user), name, displayName: name },
          challenge: globalThis.crypto.getRandomValues(new Uint8Array(32)),
          pubKeyCredParams: [{ type: "public-key", alg: -7 }, { type: "public-key", alg: -8 }],
          authenticatorSelection: { residentKey: "required", userVerification: "required" },
          extensions: { prf: { eval: { first: new Uint8Array(salt) } } } as AuthenticationExtensionsClientInputs,
        },
      })) as PublicKeyCredential | null;
      if (!c) throw new Error("No passkey was saved.");
      let prf = prfOf(c);
      // Some passkey providers give the PRF only on a sign-in, not when the passkey is made.
      if (!prf) prf = (await this.get(new Uint8Array(c.rawId), salt)).prf;
      return { credential: new Uint8Array(c.rawId), prf };
    },
    async get(credential, salt) {
      const c = (await navigator.credentials.get({
        publicKey: {
          challenge: globalThis.crypto.getRandomValues(new Uint8Array(32)),
          allowCredentials: [{ type: "public-key", id: new Uint8Array(credential) }],
          userVerification: "required",
          extensions: { prf: { eval: { first: new Uint8Array(salt) } } } as AuthenticationExtensionsClientInputs,
        },
      })) as PublicKeyCredential | null;
      if (!c) throw new Error("The passkey didn't answer.");
      return { prf: prfOf(c) };
    },
  };
}

/** The browser's IndexedDB, as a vault. CryptoKeys are stored as they are, never read out. */
export function indexedDbVault(name = "synapse"): Vault {
  const open = () =>
    new Promise<IDBDatabase>((ok, fail) => {
      const r = indexedDB.open(name, 1);
      r.onupgradeneeded = () => r.result.createObjectStore("kv");
      r.onsuccess = () => ok(r.result);
      r.onerror = () => fail(r.error);
    });
  const run = async <T,>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>) => {
    const db = await open();
    return new Promise<T>((ok, fail) => {
      const req = f(db.transaction("kv", mode).objectStore("kv"));
      req.onsuccess = () => ok(req.result);
      req.onerror = () => fail(req.error);
    });
  };
  return {
    get: (k) => run("readonly", (s) => s.get(k)),
    set: async (k, v) => {
      await run("readwrite", (s) => s.put(v, k));
    },
  };
}
