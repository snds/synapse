// The relay, from the phone (Stage L item L5.14; docs/model/relay.md). No account, password or
// token: each request is signed with the phone's own ed25519 key over a fresh challenge, as
// `sy_relay::proto::auth_message` lays it out. The relay holds only sealed frames, and a push says
// only a kind word and a count.
import { b64Decode, b64Encode, b64uEncode } from "../pair/protocol.ts";

export const DOMAIN = "sy-relay-auth-v1";

const te = new TextEncoder();

async function sha256Hex(b: Uint8Array): Promise<string> {
  const d = new Uint8Array(await globalThis.crypto.subtle.digest("SHA-256", new Uint8Array(b)));
  return [...d].map((x) => x.toString(16).padStart(2, "0")).join("");
}

/** The bytes the phone signs for one request. */
export async function authMessage(method: string, path: string, workspace: string, device: string, challenge: string, body: Uint8Array): Promise<Uint8Array<ArrayBuffer>> {
  return te.encode(`${DOMAIN}\0${method}\0${path}\0${workspace}\0${device}\0${challenge}\0${await sha256Hex(body)}`);
}

/** The relay could not be reached at all: the phone shows what it knew last (SY-S10). */
export class Offline extends Error {}

/** A browser push subscription, as `/v1/push` takes it. */
export type PushSub = { endpoint: string; p256dh: string; auth: string };

export type RelayClient = {
  /** Takes every frame waiting for this phone, and deletes them on the relay. */
  take(): Promise<Uint8Array[]>;
  /** Leaves a sealed frame for a hub. */
  leave(to: string, frame: Uint8Array): Promise<void>;
  /** The relay's push key (VAPID), for the browser's subscription. */
  pushKey(): Promise<string>;
  subscribe(sub: PushSub): Promise<void>;
  /** Hands on a sign-in request this phone scanned, for the workspace's desktops (L5.16). */
  signinAsk?(link: string): Promise<void>;
};

export type RelayOptions = {
  /** The relay's address, as the pairing desktop's relay link gave it. */
  base: string;
  workspace: string;
  device: string;
  /** The phone's ed25519 key: it signs, and is never read out. */
  sign: CryptoKey;
  fetcher?: typeof fetch;
};

export function relayClient(o: RelayOptions): RelayClient {
  const base = o.base.replace(/\/+$/, "");
  const fetcher = o.fetcher ?? ((...a: Parameters<typeof fetch>) => fetch(...a));
  const call = async (method: string, path: string, body: Uint8Array, signed: boolean): Promise<Response> => {
    const headers: Record<string, string> = { "Content-Type": "application/octet-stream" };
    let r: Response;
    try {
      if (signed) {
        const c = await fetcher(`${base}/v1/challenge`, { method: "POST" });
        if (!c.ok) throw new Error(`The relay didn't answer (${c.status}).`);
        const { challenge } = (await c.json()) as { challenge: string };
        const msg = await authMessage(method, path, o.workspace, o.device, challenge, body);
        const sig = new Uint8Array(await globalThis.crypto.subtle.sign({ name: "Ed25519" }, o.sign, msg));
        Object.assign(headers, { "Sy-Workspace": o.workspace, "Sy-Device": o.device, "Sy-Challenge": challenge, "Sy-Signature": b64Encode(sig) });
      }
      r = await fetcher(`${base}${path}`, { method, headers, body: method === "GET" ? undefined : new Uint8Array(body) });
    } catch (e) {
      if (e instanceof Error && e.message.startsWith("The relay")) throw e;
      throw new Offline("Can't reach the relay");
    }
    if (!r.ok) {
      const why = await r.json().then((j: { error?: string }) => j.error).catch(() => null);
      throw new Error(`The relay said no (${r.status})${why ? `: ${why}` : ""}.`);
    }
    return r;
  };
  return {
    async take() {
      const out: Uint8Array[] = [];
      for (;;) {
        const t = (await (await call("POST", "/v1/take", new Uint8Array(), true)).json()) as { frames: string[]; more: boolean };
        out.push(...t.frames.map(b64Decode));
        if (!t.more) return out;
      }
    },
    async leave(to, frame) {
      await call("POST", `/v1/mail/${encodeURIComponent(to)}`, frame, true);
    },
    async pushKey() {
      return ((await (await call("GET", "/v1/push/key", new Uint8Array(), false)).json()) as { key: string }).key;
    },
    async subscribe(sub) {
      await call("POST", "/v1/push", te.encode(JSON.stringify(sub)), true);
    },
    async signinAsk(link) {
      await call("POST", "/v1/signin/ask", te.encode(JSON.stringify({ link })), true);
    },
  };
}

/** A browser's PushSubscription as the relay takes it. */
export function pushSub(s: PushSubscription): PushSub {
  const key = (n: PushEncryptionKeyName) => {
    const k = s.getKey(n);
    if (!k) throw new Error("The browser gave no push key.");
    return b64uEncode(new Uint8Array(k));
  };
  return { endpoint: s.endpoint, p256dh: key("p256dh"), auth: key("auth") };
}
