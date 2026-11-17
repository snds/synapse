// The phone's side of `sy_hub::stream::accept` (Stage L item L5.14): a hub's event batch counts on
// the phone only when its key is trusted for that device with the `full` scope, its signature
// matches, it starts exactly at the phone's cursor for that device, and every event is in order,
// from that device and no more than the stream allows. Each check has the hub's words, so a
// refusal reads the same on both sides.
import type { Sealed } from "../../../app/src/generated/Sealed.ts";
import type { StreamEvent } from "../../../app/src/generated/StreamEvent.ts";
import { b64Decode } from "../pair/protocol.ts";

export type { Sealed, StreamEvent };

export const VERSION = 1;
const DOMAIN = "sy-hub-stream-v1";
const WHAT_MAX = 300;
const VALUE_MAX = 512;
const DATA_KEYS = ["hook", "tool", "outcome", "gate", "path", "ms"];

/** A key the phone trusts: from its roster, which pairing gave it and the hubs keep current. */
export type Trusted = { device: string; sign: string; scope: "full" | "phone"; removed?: boolean };

/** The family a kind belongs to, as `stream::family` says. */
export function family(kind: string): string {
  if (["begin", "end", "lost", "item", "pin"].includes(kind)) return "session";
  if (["claim", "release", "reserve", "paused", "cleared"].includes(kind)) return "claim";
  if (kind === "device-removed") return "lease";
  if (kind === "gate") return "gate";
  if (kind === "lease-passed" || kind === "family") return "handoff";
  if (kind === "lease" || kind.startsWith("lease-")) return "lease";
  if (kind === "handoff" || kind.startsWith("handoff-")) return "handoff";
  return "other";
}

const token = (s: string) => {
  const n = [...s].length;
  return n >= 1 && n <= 64 && /^[A-Za-z0-9._:@-]+$/.test(s);
};
// Rust's `char::is_control`: C0, DEL and C1.
const plain = (s: string, max: number) => [...s].length <= max && !/[\u0000-\u001f\u007f-\u009f]/.test(s);

/** Whether an event may cross: typed facts only, short plain text (`stream::clean`). */
export function clean(e: StreamEvent): boolean {
  return (
    token(e.kind) &&
    plain(e.what, WHAT_MAX) &&
    plain(e.repo, 4096) &&
    (e.session == null || token(e.session)) &&
    (e.data == null || Object.entries(e.data).every(([k, v]) => DATA_KEYS.includes(k) && typeof v === "string" && plain(v, VALUE_MAX)))
  );
}

/** One event as serde writes it: the struct's field order, `data` left out when empty, its keys sorted. */
function eventValue(e: StreamEvent): Record<string, unknown> {
  const o: Record<string, unknown> = {
    device: e.device, seq: e.seq, at: e.at, time: e.time, repo: e.repo, kind: e.kind, family: e.family,
    session: e.session ?? null, what: e.what,
  };
  if (e.data != null) o.data = Object.fromEntries(Object.entries(e.data).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  return o;
}

/** The bytes a batch's signature covers (`stream::signed_bytes`). */
export function signedBytes(s: Sealed): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(
    JSON.stringify({
      domain: DOMAIN, v: s.v, device: s.device, after: s.after, through: s.through,
      events: s.events.map(eventValue), alg: s.signature.alg, key: s.signature.key,
    }),
  );
}

async function verify(publicB64: string, s: Sealed): Promise<boolean> {
  if (s.signature.alg !== "ed25519") return false;
  try {
    const k = await globalThis.crypto.subtle.importKey("raw", b64Decode(publicB64), { name: "Ed25519" }, false, ["verify"]);
    return await globalThis.crypto.subtle.verify({ name: "Ed25519" }, k, b64Decode(s.signature.sig), signedBytes(s));
  } catch {
    return false;
  }
}

/**
 * Checks a batch from a hub before its events count, given the phone's cursor for that device.
 * Returns its events; the cursor becomes `through`. Throws, in the hub's words, when it is refused.
 */
export async function accept(trusted: Map<string, Trusted>, s: Sealed, cursor: number): Promise<StreamEvent[]> {
  if (s.v !== VERSION) throw new Error(`stream version ${s.v} isn't known here`);
  const k = trusted.get(s.signature.key);
  if (!k) throw new Error(`${s.signature.key}: this key isn't trusted`);
  if (k.device !== s.device || k.removed) throw new Error(`${s.signature.key}: this key isn't trusted for ${s.device}`);
  // A scoped key (a phone's) reads; it never writes a stream (LS14).
  if (k.scope !== "full") throw new Error(`${s.signature.key}: this key may not send a stream`);
  if (!(await verify(k.sign, s))) throw new Error("the batch's signature doesn't match");
  if (s.after < cursor) throw new Error(`a replay: events up to ${cursor} were read already`);
  if (s.after > cursor) throw new Error(`a gap: this batch starts after ${s.after}, the reader is at ${cursor}`);
  if (s.through < s.after) throw new Error("the batch's range is backwards");
  let last = s.after;
  for (const e of s.events) {
    if (e.device !== s.device || e.seq <= last || e.seq > s.through) throw new Error(`event ${e.seq} is out of order or range`);
    if (!clean(e) || e.family !== family(e.kind)) throw new Error(`event ${e.seq} carries more than the stream allows`);
    last = e.seq;
  }
  return s.events;
}
