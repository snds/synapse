// What the phone knows (Stage L item L5.14): one read view per desktop, built only from frames that
// opened and checked. The phone is a viewer and an approver, never a copy of the workspace: it keeps
// each hub's sessions, asks and devices as the hub last said them, and the hub's own events after
// its cursor. Nothing here writes anything but the phone's own decisions.
import type { PhoneDeviceLine } from "../../../app/src/generated/PhoneDeviceLine.ts";
import type { PhoneDown } from "../../../app/src/generated/PhoneDown.ts";
import type { PhoneSessionLine } from "../../../app/src/generated/PhoneSessionLine.ts";
import type { PhoneUp } from "../../../app/src/generated/PhoneUp.ts";
import { verifyEntry, type Entry } from "../pair/protocol.ts";
import type { PhoneAsk, PhoneDecision } from "./decide.ts";
import { accept, type StreamEvent, type Trusted } from "./stream.ts";

export type { PhoneDeviceLine, PhoneDown, PhoneSessionLine, PhoneUp };

export const VERSION = 1;
/** The newest events kept per hub. */
export const KEEP_EVENTS = 200;

/** One desktop, as its last frame said. */
export type HubView = {
  device: string;
  name: string;
  /** The last frame number read from it. */
  n: number;
  /** How far its stream has been read. */
  cursor: number;
  /** The cursor last told to it. */
  told: number;
  /** Its clock when it made the last frame, in seconds. */
  at: number;
  /** This phone's clock when that frame arrived, in milliseconds. */
  heard: number;
  /** Its last batch started past the cursor; the next frame mends it. */
  gap: boolean;
  sessions: PhoneSessionLine[];
  asks: PhoneAsk[];
  devices: PhoneDeviceLine[];
  events: StreamEvent[];
};

export type View = {
  me: { device: string; key: string };
  /** Keys the phone trusts, by key id. */
  trusted: Record<string, Trusted>;
  hubs: Record<string, HubView>;
  /** This phone's last frame number. */
  sent: number;
  /** Decisions made here that no hub has confirmed yet, by ask id. */
  pending: Record<string, PhoneDecision>;
};

/** The view right after pairing: the roster the pairing desktop vouched for. */
export function fresh(me: { device: string; key: string }, roster: Entry[]): View {
  const trusted: Record<string, Trusted> = {};
  for (const e of roster) trusted[e.key] = { device: e.device, sign: e.sign, scope: e.scope };
  return { me, trusted, hubs: {}, sent: 0, pending: {} };
}

export const trustedMap = (v: View) => new Map(Object.entries(v.trusted));

/** The trusted desktop with this device id: its signing key, or none. */
export function desktop(v: View, device: string): Trusted | null {
  return Object.values(v.trusted).find((t) => t.device === device && t.scope === "full" && !t.removed) ?? null;
}

/**
 * Applies one opened frame from a hub. Returns the new view, and a sentence for anything refused
 * in it. An older frame than the last one read changes nothing.
 */
export async function apply(v: View, d: PhoneDown, now = Date.now()): Promise<{ view: View; refused: string[] }> {
  const refused: string[] = [];
  if (d.v !== VERSION || d.to !== v.me.device || !desktop(v, d.from)) {
    return { view: v, refused: [`a frame from ${d.from} isn't for this phone`] };
  }
  const prev = v.hubs[d.from];
  if (prev && d.n <= prev.n) return { view: v, refused };
  // The roster: an entry counts only when a desktop this phone already trusts signed it.
  const trusted = { ...v.trusted };
  for (const e of d.roster as Entry[]) {
    if (trusted[e.key]) continue;
    const by = trusted[e.by_key];
    if (!by || by.scope !== "full" || by.device !== e.by || by.removed) continue;
    if (await verifyEntry(e, by.sign)) trusted[e.key] = { device: e.device, sign: e.sign, scope: e.scope };
    else refused.push(`${e.device}: a roster entry whose signature doesn't match`);
  }
  // A device the hub no longer lists was removed.
  if (d.devices.length) {
    const listed = new Set(d.devices.map((x) => x.device));
    for (const [k, t] of Object.entries(trusted)) if (!listed.has(t.device) && !t.removed) trusted[k] = { ...t, removed: true };
  }
  let cursor = prev?.cursor ?? 0;
  let events = prev?.events ?? [];
  let gap = false;
  try {
    // Checked in full, whatever the cursor, before anything in it counts (as the hubs do).
    const got = await accept(new Map(Object.entries(trusted)), d.batch, d.batch.after);
    if (d.batch.after > cursor) gap = true;
    else if (d.batch.through > cursor) {
      events = [...events, ...got.filter((e) => e.seq > cursor)].slice(-KEEP_EVENTS);
      cursor = d.batch.through;
    }
  } catch (e) {
    refused.push(`a batch from ${d.from}: ${(e as Error).message}`);
  }
  const hub: HubView = {
    device: d.from, name: d.name, n: d.n, cursor, told: prev?.told ?? -1, at: d.at, heard: now, gap,
    sessions: d.sessions, asks: d.asks, devices: d.devices, events,
  };
  // A decision the hub now shows as decided, or no longer lists, is done.
  const pending = { ...v.pending };
  for (const [id, p] of Object.entries(pending)) {
    if (p.hub !== d.from) continue;
    const a = d.asks.find((x) => x.id === id);
    if (!a || a.state !== "waiting") delete pending[id];
  }
  return { view: { ...v, trusted, hubs: { ...v.hubs, [d.from]: hub }, pending }, refused };
}

/** The frame this phone owes a hub: how far it has read, and its decisions for that hub. */
export function up(v: View, hub: string, force = false): { view: View; up: PhoneUp } | null {
  const h = v.hubs[hub];
  const cursor = h?.cursor ?? 0;
  const decisions = Object.values(v.pending).filter((p) => p.hub === hub);
  if (!force && h && h.told === cursor && !decisions.length) return null;
  const n = v.sent + 1;
  const u: PhoneUp = { v: VERSION, from: v.me.device, to: hub, n, read: cursor, decisions };
  const hubs = h ? { ...v.hubs, [hub]: { ...h, told: cursor } } : v.hubs;
  return { view: { ...v, sent: n, hubs }, up: u };
}

/** Records a decision to send. */
export const queue = (v: View, d: PhoneDecision): View => ({ ...v, pending: { ...v.pending, [d.ask]: d } });

// ---- What the screens read.

/** An ask, with the hub that asked. */
export type AskOf = PhoneAsk & { hub: string; hubName: string };

/** Every ask still waiting, newest first. A join seen by several desktops shows once. */
export function waiting(v: View): AskOf[] {
  const seen = new Set<string>();
  const out: AskOf[] = [];
  for (const h of Object.values(v.hubs))
    for (const a of h.asks) {
      if (a.state !== "waiting" || v.pending[a.id]) continue;
      const key = a.kind === "undo-join" ? `join:${a.device}` : `${h.device}:${a.id}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ ...a, hub: h.device, hubName: h.name });
    }
  return out.sort((a, b) => b.asked - a.asked);
}

/** A session, with the machine it runs on. */
export type SessionOf = PhoneSessionLine & { hub: string; machine: string; waits: boolean };

export function sessions(v: View): SessionOf[] {
  const asks = waiting(v);
  return Object.values(v.hubs)
    .flatMap((h) =>
      h.sessions.map((s) => ({ ...s, hub: h.device, machine: h.name, waits: asks.some((a) => a.hub === h.device && a.session === s.id) })),
    )
    .sort((a, b) => Number(!!a.ended) - Number(!!b.ended) || Number(b.waits) - Number(a.waits) || b.started - a.started);
}

/** A device, merged across what every hub says. */
export type DeviceOf = { device: string; name: string; scope: "full" | "phone"; seen: number | null; me: boolean };

export function devices(v: View): DeviceOf[] {
  const by = new Map<string, DeviceOf>();
  for (const h of Object.values(v.hubs))
    for (const d of h.devices) {
      const old = by.get(d.device);
      const seen = d.seen_at ?? null;
      by.set(d.device, {
        device: d.device,
        name: d.name ?? old?.name ?? d.device,
        scope: d.scope,
        seen: Math.max(seen ?? 0, old?.seen ?? 0) || null,
        me: d.device === v.me.device,
      });
    }
  return [...by.values()].sort((a, b) => Number(a.me) - Number(b.me) || Number(a.scope === "phone") - Number(b.scope === "phone"));
}

/** When the phone last heard from any hub, by its own clock; none before the first frame. */
export const heard = (v: View): number | null => Math.max(0, ...Object.values(v.hubs).map((h) => h.heard)) || null;

/** One alert on the Alerts screen. */
export type Alert = { id: string; sender: string; at: number; subject: string; preview: string; ask?: AskOf };

/** What happened that asks something of the person, newest first: asks, pauses and removals. */
export function alerts(v: View): Alert[] {
  const out: Alert[] = [];
  for (const a of waiting(v)) {
    out.push({
      id: `ask:${a.hub}:${a.id}`,
      sender: a.kind === "undo-join" ? "Synapse" : (a.app ?? a.hubName),
      at: a.asked,
      subject: a.kind === "undo-join" ? a.title : `Approval waiting: ${a.title}`,
      preview: a.summary,
      ask: a,
    });
  }
  for (const h of Object.values(v.hubs))
    for (const e of h.events) {
      if (e.kind !== "paused" && e.kind !== "device-removed") continue;
      out.push({ id: `ev:${h.device}:${e.seq}`, sender: "Synapse", at: e.at, subject: e.kind === "paused" ? `${e.session ?? "A session"} paused on ${h.name}` : "A device was removed", preview: e.what });
    }
  return out.sort((a, b) => b.at - a.at);
}
