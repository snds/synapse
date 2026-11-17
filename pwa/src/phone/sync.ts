// One round between the phone and its desktops, through the relay (Stage L item L5.14): take every
// frame left for the phone, open each from a desktop it trusts (LS12: opened only here), check and
// apply it, then send each desktop how far the phone has read and any decisions, sealed for it.
import type { PhoneDown } from "../../../app/src/generated/PhoneDown.ts";
import type { DeviceKeys } from "../pair/protocol.ts";
import type { RelayClient } from "./relay.ts";
import { open, peek, peerPublic, seal } from "./seal.ts";
import { apply, desktop, up, type View } from "./view.ts";

const te = new TextEncoder();
const td = new TextDecoder();

export type Round = { view: View; refused: string[]; got: number };

/**
 * One round. `hello` asks every desktop for its whole view again (on opening the app, when the
 * phone holds nothing yet). Throws `Offline` when the relay can't be reached.
 */
export async function round(relay: RelayClient, keys: DeviceKeys, v: View, hello = false): Promise<Round> {
  const refused: string[] = [];
  let got = 0;
  for (const f of await relay.take()) {
    const h = peek(f);
    const sender = h && desktop(v, h.from);
    if (!h || !sender) {
      refused.push(`a frame from ${h?.from ?? "an unknown sender"}: not a trusted desktop`);
      continue;
    }
    try {
      const { from, plain } = await open(keys.link, v.me.device, f, (d) => (d === h.from ? peerPublic(sender.sign) : null));
      const d = JSON.parse(td.decode(plain)) as PhoneDown;
      if (d.from !== from) throw new Error("its envelope doesn't match");
      const r = await apply(v, d);
      v = r.view;
      refused.push(...r.refused);
      got++;
    } catch (e) {
      refused.push(`a frame from ${h.from}: ${(e as Error).message}`);
    }
  }
  // Every desktop this phone knows of, and the pairing desktop before the first frame.
  const hubs = new Set([...Object.keys(v.hubs), ...Object.values(v.trusted).filter((t) => t.scope === "full" && !t.removed).map((t) => t.device)]);
  for (const hub of hubs) {
    const t = desktop(v, hub);
    if (!t) continue;
    const next = up(v, hub, hello);
    if (!next) continue;
    const frame = await seal(keys.link, v.me.device, hub, peerPublic(t.sign), te.encode(JSON.stringify(next.up)));
    await relay.leave(hub, frame);
    v = next.view;
  }
  return { view: v, refused, got };
}
