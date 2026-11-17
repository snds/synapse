// Pairing's mailbox on the relay (`sy-relay`'s meeting place, `POST /v1/pair/<name>` and
// `POST /v1/pair/<name>/take`). The phone has no key the relay knows yet, so these calls are not
// signed; what they carry is sealed by pairing itself, and the names are ones only the phone and
// the desktop can work out. The relay keeps only pairing's sealed shapes, for ten minutes.
import { b64Decode, type Mailbox } from "./protocol.ts";

export function relayMailbox(relay: string, fetcher: typeof fetch = fetch): Mailbox {
  const base = relay.replace(/\/+$/, "");
  return {
    async put(to, frame) {
      const r = await fetcher(`${base}/v1/pair/${encodeURIComponent(to)}`, {
        method: "POST",
        headers: { "Content-Type": "application/octet-stream" },
        body: new Uint8Array(frame),
      });
      if (!r.ok) throw new Error(`The relay didn't take the message (${r.status}).`);
    },
    async take(me) {
      const r = await fetcher(`${base}/v1/pair/${encodeURIComponent(me)}/take`, { method: "POST" });
      if (!r.ok) throw new Error(`The relay didn't answer (${r.status}).`);
      return ((await r.json()) as string[]).map(b64Decode);
    },
  };
}
