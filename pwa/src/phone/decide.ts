// A phone's answer to something a hub asked (Stage L item L5.14; LS15). The answer carries the
// ask's one-time value and is signed with the phone's own ed25519 key; the hub that asked counts it
// once, before its deadline, and only from a phone key it trusts (`sy_hub::phone::decide`). The
// signed bytes are a JSON array in a fixed order, the same as the hub's `Decision::signed_bytes`.
import type { PhoneAsk } from "../../../app/src/generated/PhoneAsk.ts";
import type { PhoneDecision } from "../../../app/src/generated/PhoneDecision.ts";
import type { PhoneVerdict } from "../../../app/src/generated/PhoneVerdict.ts";
import { b64Encode } from "../pair/protocol.ts";

export type { PhoneAsk, PhoneDecision, PhoneVerdict };

export const VERSION = 1;
const DOMAIN = "sy-phone-decision-v1";

/** The bytes a decision's signature covers. */
export function decisionBytes(d: Omit<PhoneDecision, "sig">): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify([DOMAIN, d.v, d.hub, d.ask, d.nonce, d.verdict, d.device, d.key, d.at]));
}

/** Who this phone is, as the roster names it. */
export type Me = { device: string; key: string; sign: CryptoKey };

/** Answers one ask from `hub`, signed. `at` is this phone's clock, in seconds; the hub's clock decides. */
export async function decide(me: Me, hub: string, ask: PhoneAsk, verdict: PhoneVerdict, at = Math.floor(Date.now() / 1000)): Promise<PhoneDecision> {
  const d = { v: VERSION, hub, ask: ask.id, nonce: ask.nonce, verdict, device: me.device, key: me.key, at };
  const sig = new Uint8Array(await globalThis.crypto.subtle.sign({ name: "Ed25519" }, me.sign, decisionBytes(d)));
  return { ...d, sig: b64Encode(sig) };
}
