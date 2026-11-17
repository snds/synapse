// The fallback sign-in page's requests (Stage L item L5.16; plan 18 §6.5; D260): the reverse of a
// pairing code, as the desktop's `sy_hub::pair::Request`. `vector.json`, written by sy-hub's tests,
// keeps the two byte for byte the same (signin.test.ts).
//
// A device that isn't paired makes a fresh id and secret and shows them as a QR code for
// `<relay>/signin#1.<payload>`. A desktop that reads it leaves its sealed offer in the meeting place
// under that id, as it does for a typed code. This side then runs pairing's own `join` with the
// ticket, so the words, "Matches" and the passkey are pairing's. The request grants nothing alone.
import { b64uDecode, b64uEncode, random, type Ticket } from "../pair/protocol.ts";

export const PAGE = "/signin";
export const VERSION = 1;
/** How long a request's QR shows before a fresh one replaces it, in seconds: a code's two minutes. */
export const TTL_S = 120;

const te = new TextEncoder();
const td = new TextDecoder();
type Bytes = Uint8Array<ArrayBuffer>;

export type Request = { relay: string; id: Bytes; psk: Bytes; name: string };

/** A new request from this device. Fresh id and secret each time. */
export function makeRequest(relay: string, name: string, id: Uint8Array = random(16), psk: Uint8Array = random(32)): Request {
  return { relay: relay.replace(/\/+$/, ""), id: new Uint8Array(id), psk: new Uint8Array(psk), name };
}

/** The QR code's link. Its keys in the desktop's order: r, i, s, n. */
export function requestLink(r: Request): string {
  const body = JSON.stringify({ r: r.relay, i: b64uEncode(r.id), s: b64uEncode(r.psk), n: r.name });
  return `${r.relay}${PAGE}#${VERSION}.${b64uEncode(te.encode(body))}`;
}

/** Reads a request's link, from anywhere in `text`. */
export function parseRequest(text: string): Request {
  const marker = `${PAGE}#${VERSION}.`;
  const at = text.indexOf(marker);
  if (at < 0) throw new Error("This isn't a sign-in link.");
  const payload = text.slice(at + marker.length).match(/^[A-Za-z0-9_-]*/)![0];
  let b: { r?: unknown; i?: unknown; s?: unknown; n?: unknown };
  try {
    b = JSON.parse(td.decode(b64uDecode(payload)));
  } catch {
    throw new Error("This sign-in link is damaged.");
  }
  const keys = Object.keys(b);
  if (keys.length !== 4 || ["r", "i", "s", "n"].some((k) => typeof (b as Record<string, unknown>)[k] !== "string")) {
    throw new Error("This sign-in link is damaged.");
  }
  const relay = (b.r as string).replace(/\/+$/, "");
  if (!/^https?:\/\//.test(relay)) throw new Error("This sign-in link names no relay.");
  const name = (b.n as string).trim();
  if (!name || [...name].length > 64 || /[\u0000-\u001f\u007f-\u009f]/.test(name)) throw new Error("This sign-in link's device name isn't usable.");
  const id = b64uDecode(b.i as string);
  const psk = b64uDecode(b.s as string);
  if (id.length !== 16 || psk.length !== 32) throw new Error("This sign-in link is damaged.");
  return { relay, id, psk, name };
}

/** What this device holds while it waits: a typed code's ticket, whose desktop key comes from the desktop's sealed offer. */
export function ticketOf(r: Request): Ticket {
  return { relay: r.relay, id: r.id, psk: r.psk, desktop: null, name: null, workspace: null };
}
