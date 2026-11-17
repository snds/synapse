// The rows of the Devices table (SY-70), from the service's `devices` answer: each trusted device
// once, by name, with its last sync, its key in words and a state word. Removed keys don't show:
// a device removed and paired again shows once, with its new key.
import type { DeviceJoin } from "../../generated/DeviceJoin.ts";
import type { PeerStatus } from "../../generated/PeerStatus.ts";
import type { RosterDevice } from "../../generated/RosterDevice.ts";
import { ago } from "../../lib/access-screens.ts";

export type DevicesAnswer = {
  devices: RosterDevice[];
  joins: DeviceJoin[];
  peers: PeerStatus[];
  relay_pending: string[];
  /** When this desktop last sent each phone its view (L5.19): a phone's last sync. */
  phones_sent?: Record<string, number>;
};

export type DeviceRow = {
  device: string;
  name: string;
  this: boolean;
  scope: RosterDevice["scope"];
  key: string;
  lastSync: string;
  keyWords: string;
  state: "synced" | "asleep" | "new" | "this";
  addedAt: number | null;
  addedBy: string | null;
};

/** A day after the last frame, a desktop counts as asleep. */
const AWAKE_S = 24 * 60 * 60;

/** A key id's fingerprint, as the details show it: `7F3A-C210`. */
export function fingerprint(key: string): string {
  const hex = key.split("-").pop() ?? "";
  return hex.length === 8 ? `${hex.slice(0, 4)}-${hex.slice(4)}`.toUpperCase() : hex.toUpperCase();
}

export function deviceRows(a: DevicesAnswer, now = Date.now() / 1000): DeviceRow[] {
  const names = new Map(a.devices.filter((d) => d.name).map((d) => [d.device, d.name as string]));
  const seen = new Map<string, number | null>(a.peers.map((p) => [p.device, p.seen_at]));
  // A phone sends only its decisions: its last sync is when it was last sent its view.
  for (const [d, at] of Object.entries(a.phones_sent ?? {})) seen.set(d, at);
  const rows = a.devices
    .filter((d) => !d.removed && !d.device.startsWith("fleet-"))
    .map((d): DeviceRow => {
      const at = seen.get(d.device) ?? null;
      const phone = d.scope === "phone";
      const name = names.get(d.device) ?? (d.this ? "This desktop" : d.device);
      return {
        device: d.device,
        name: d.this ? `${name} · this device` : name,
        this: d.this,
        scope: d.scope,
        key: d.key,
        lastSync: d.this ? "—" : at ? ago(at, now) : "Not yet",
        keyWords: phone ? "Phone key, limited" : "Device key",
        state: d.this ? "this" : at === null ? "new" : now - at > AWAKE_S ? "asleep" : "synced",
        addedAt: d.added_at,
        addedBy: d.added_by ? (names.get(d.added_by) ?? d.added_by) : null,
      };
    });
  // This device first, then by name.
  return rows.sort((x, y) => Number(y.this) - Number(x.this) || x.name.localeCompare(y.name));
}

export const STATE_WORD: Record<DeviceRow["state"], string> = {
  synced: "Synced",
  asleep: "Asleep",
  new: "Not synced yet",
  this: "This device",
};

/** What a key lets its device do, in a sentence. */
export function canWords(scope: DeviceRow["scope"]): string {
  return scope === "phone" ? "See live sessions, approve or decline" : "Read and change the workspace, claim, hand off and approve";
}

/** The day a device was added, and by whom. */
export function pairedWords(r: DeviceRow): string {
  if (!r.addedAt) return "Before pairing";
  const day = new Date(r.addedAt * 1000).toISOString().slice(0, 10);
  return r.addedBy ? `${day}, by ${r.addedBy}` : day;
}
