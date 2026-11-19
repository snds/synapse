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
  /** As the table shows it: this device's name ends with where it is ("Voyager-2 · this Mac"). */
  name: string;
  /** The device's own name, without that ending. */
  deviceName: string;
  this: boolean;
  scope: RosterDevice["scope"];
  key: string;
  lastSync: string;
  keyWords: string;
  state: "synced" | "asleep" | "new";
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

/**
 * This device as the system knows it (the service's `profile`): its name, for when the roster has
 * none, and its system, for the words that mark it ("this Mac").
 */
export type Here = { device?: string | null; system?: string | null };

/**
 * The words that mark this device in the table, once: "this Mac", "this PC", else "this computer"
 * (decisions §5, as Settings names its device group: the device's own kind of name).
 */
export function hereWords(system?: string | null): string {
  return system === "macos" ? "this Mac" : system === "windows" ? "this PC" : "this computer";
}

export function deviceRows(a: DevicesAnswer, now = Date.now() / 1000, here: Here = {}): DeviceRow[] {
  const names = new Map(a.devices.filter((d) => d.name).map((d) => [d.device, d.name as string]));
  const seen = new Map<string, number | null>(a.peers.map((p) => [p.device, p.seen_at]));
  // A phone sends only its decisions: its last sync is when it was last sent its view.
  for (const [d, at] of Object.entries(a.phones_sent ?? {})) seen.set(d, at);
  // This device's last sync is its latest exchange with any other device: the last frame it heard,
  // or the last view it sent a phone. None yet, and it hasn't synced.
  const latest = [...seen.values()].reduce<number | null>((m, at) => (at !== null && (m === null || at > m) ? at : m), null);
  const rows = a.devices
    .filter((d) => !d.removed && !d.device.startsWith("fleet-"))
    .map((d): DeviceRow => {
      const at = d.this ? latest : (seen.get(d.device) ?? null);
      const phone = d.scope === "phone";
      // With no name in the roster, this device takes the name its system gives it.
      const name = names.get(d.device) ?? (d.this ? here.device || "This desktop" : d.device);
      return {
        device: d.device,
        name: d.this ? `${name} · ${hereWords(here.system)}` : name,
        deviceName: name,
        this: d.this,
        scope: d.scope,
        key: d.key,
        lastSync: at ? ago(at, now) : "Not yet",
        keyWords: phone ? "Phone key, limited" : "Device key",
        // This device is never asleep: it is the one showing the list.
        state: at === null ? "new" : !d.this && now - at > AWAKE_S ? "asleep" : "synced",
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
