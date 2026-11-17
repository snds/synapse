// The relay's mailbox over HTTPS, for pairing's messages. The relay server is L5.10's, and so is
// its wire protocol: this follows the shape `sy_hub::links::Mailbox` names (put a frame for a name,
// take every frame for a name). TODO(L5.10): match the relay's routes once they land.
import { b64uDecode, b64uEncode, type Mailbox } from "./protocol.ts";

export function relayMailbox(relay: string, fetcher: typeof fetch = fetch): Mailbox {
  const base = relay.replace(/\/+$/, "");
  return {
    async put(to, frame) {
      const r = await fetcher(`${base}/v1/mailbox/${encodeURIComponent(to)}`, { method: "POST", body: b64uEncode(frame) });
      if (!r.ok) throw new Error(`The relay didn't take the message (${r.status}).`);
    },
    async take(me) {
      const r = await fetcher(`${base}/v1/mailbox/${encodeURIComponent(me)}/take`, { method: "POST" });
      if (!r.ok) throw new Error(`The relay didn't answer (${r.status}).`);
      const frames = (await r.json()) as string[];
      return frames.map(b64uDecode);
    },
  };
}
