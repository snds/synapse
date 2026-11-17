// The recovery kit's check on the fallback sign-in page (Stage L item L5.16; LS16). Before the
// phone leaves its restore hello, it signs one request to the relay as the kit's fleet key, made
// from the kit exactly as `sy_hub::kit::Kit::fleet` makes it. A kit for a retired fleet key is no
// longer a member, so the relay refuses it at once, and counts the try against the attempt limit.
// The words never leave the phone: only a signature made with a key from them does.
import { b64Encode, b64uDecode, hkdf } from "../pair/protocol.ts";
import { authMessage } from "../phone/relay.ts";
import type { Kit } from "../restore/kit.ts";

const te = new TextEncoder();
const SALT = "sy-kit-v1";
const LABEL_SIGN = "sy-kit-v1 fleet";
const PKCS8 = [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

export type FleetKey = { device: string; public: string; sign: CryptoKey };

/** The kit's fleet key: its relay device id (`fleet-<8 hex>`), public key (base64) and signer. */
export async function fleetKey(k: Kit): Promise<FleetKey> {
  const seed = await hkdf(te.encode(SALT), k.bytes.slice(0, 22), LABEL_SIGN, new Uint8Array(0), 32);
  const der = new Uint8Array([...PKCS8, ...seed]);
  const full = await crypto.subtle.importKey("pkcs8", der, { name: "Ed25519" }, true, ["sign"]);
  const jwk = await crypto.subtle.exportKey("jwk", full);
  const pub = b64uDecode(jwk.x!);
  const sign = await crypto.subtle.importKey("pkcs8", der, { name: "Ed25519" }, false, ["sign"]);
  der.fill(0);
  seed.fill(0);
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", pub));
  const device = `fleet-${[...h.slice(0, 4)].map((b) => b.toString(16).padStart(2, "0")).join("")}`;
  return { device, public: b64Encode(pub), sign };
}

/** The relay said no. `locked` when the attempt limit is reached. */
export class Refused extends Error {
  readonly locked: boolean;
  constructor(message: string, locked: boolean) {
    super(message);
    this.locked = locked;
  }
}

/** Asks the relay whether this kit is the live one. Returns the relay workspace it opens. */
export async function checkKit(relay: string, k: Kit, workspace: string | null, fetcher: typeof fetch = fetch): Promise<string> {
  const base = relay.replace(/\/+$/, "");
  const fk = await fleetKey(k);
  const c = await fetcher(`${base}/v1/challenge`, { method: "POST" });
  if (!c.ok) throw new Error(`The relay didn't answer (${c.status}).`);
  const { challenge } = (await c.json()) as { challenge: string };
  const path = "/v1/signin/kit";
  const msg = await authMessage("POST", path, workspace ?? "", fk.device, challenge, new Uint8Array());
  const sig = new Uint8Array(await crypto.subtle.sign({ name: "Ed25519" }, fk.sign, msg));
  const headers: Record<string, string> = { "Sy-Device": fk.device, "Sy-Challenge": challenge, "Sy-Signature": b64Encode(sig) };
  if (workspace) headers["Sy-Workspace"] = workspace;
  const r = await fetcher(`${base}${path}`, { method: "POST", headers, body: new Uint8Array() });
  if (r.ok) return ((await r.json()) as { workspace: string }).workspace;
  const why = await r.json().then((j: { error?: string }) => j.error).catch(() => null);
  if (r.status === 429) throw new Refused(why ?? "Sign-in is locked here for a while after too many tries.", true);
  if (r.status === 401) throw new Refused(why ?? "This recovery kit doesn't open a workspace here.", false);
  throw new Error(`The relay said no (${r.status}).`);
}
