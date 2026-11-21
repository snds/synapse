// SY-71 and SY-72's words: the routes, the relay choice, the home server's apps. Plain functions, so
// `npm test` runs them. The screens show state and actions, not reasons (D271); linking is
// invisible unless security needs it (D270), so the relay's normal state is one quiet line.
import type { PeerStatus } from "../../generated/PeerStatus.ts";
import type { RelayKind } from "../../generated/RelayKind.ts";
import type { SyncRoute } from "../../generated/SyncRoute.ts";
import type { TransportStatus } from "../../generated/TransportStatus.ts";
import { ago } from "../../lib/access-screens.ts";

/** What the service says about the relay (`relay_state`). */
export type RelayState = {
  kind: RelayKind | null;
  url: string | null;
  workspace: string | null;
  linked_at?: number;
  /** `linked`, `unreachable`, `needs-code`, `needs-trusted-device`, `relay-changed`, `several`, `none`. */
  state: string;
  verified_at: number | null;
  about: { kind: string; bundles: boolean; sees: string[]; never_sees: string[] } | null;
  usage: { bytes: number; cap: number; bundles_on: boolean; devices: string[] } | null;
  signin: SigninRequest[];
  updates: { apps: ServerApp[] } | null;
  synced_at: number | null;
  down: string[];
  error: string | null;
  hosted_url: string | null;
};

export type SigninRequest = { link: string; via: string; who: string; name: string; at: number };

/** One app on the home server (`sy_relay::updates::AppStatus`). */
export type ServerApp = {
  app: string;
  name: string;
  state: "idle" | "not_installed" | "off" | "up_to_date" | "available" | "updating" | "updated" | "rolling_back" | "rolled_back" | "failed";
  version: string | null;
  offered: string | null;
  previous: string | null;
  services: string[];
  error: string | null;
  off: string | null;
  checked: number | null;
  /** `service-app`: the product's own service app runs its updates; the relay only shows its status (X15e). */
  managed?: "service-app";
  /** That product's own Settings → Updates, where its owner accepts and rolls back. */
  link?: string;
  /** Whether the offered release is already on the server. */
  downloaded?: boolean;
};

/** Whether another product's own service app runs this app's updates, so this Mac only shows them. */
export const runByServiceApp = (a: ServerApp) => a.managed === "service-app";

/** The three routes SY-71 lists, in the order they are tried. A git remote, when set up, is fourth. */
export const ROUTES: { route: SyncRoute; title: string; meta: string }[] = [
  { route: "direct", title: "Local network or Tailscale", meta: "Desktops that can reach each other directly" },
  { route: "iroh", title: "iroh, peer to peer", meta: "Desktops on different networks // dials by device key" },
  { route: "relay", title: "Synapse relay", meta: "The phone, and the last resort // encrypted" },
];

/** A route's state word: `In use` when a frame went by it, `Ready` when set up, else `Off`. */
export function routeState(route: SyncRoute, t: TransportStatus | undefined): "In use" | "Ready" | "Off" {
  if (!t || !t.routes.includes(route)) return "Off";
  return t.peers.some((p) => p.route === route || p.heard === route) ? "In use" : "Ready";
}

/** The relay route's meta line, with the relay's kind when it is in use. */
export function relayMeta(kind: RelayKind | null): string {
  if (kind === "home") return "The phone, and the last resort // your home server // encrypted";
  if (kind === "hosted") return "The phone, and the last resort // hosted by Synapse // encrypted";
  return ROUTES[2].meta;
}

/** One peer's line under a route: `Work MBP · 14 min ago`. */
export function peerLine(p: PeerStatus, name: string, now = Date.now() / 1000): string {
  return p.sent_at ? `${name} · ${ago(p.sent_at, now)}` : `${name} · not yet`;
}

/** The relay's quiet status line (SY-72's right column, D270). */
export function relayLine(r: RelayState, now = Date.now() / 1000): string {
  switch (r.state) {
    case "linked":
      return r.verified_at ? `Linked automatically. Verified ${ago(r.verified_at, now)}.` : "Linked automatically.";
    case "unreachable":
      return "Not reached yet. Synapse keeps trying.";
    case "needs-code":
      return "Needs its link code, from the server's log.";
    case "needs-trusted-device":
      return "Sign in from a trusted device: pair this one from a device that already uses the relay.";
    case "relay-changed":
      return "A different relay answered at this address. Nothing was sent to it.";
    case "several":
      return "More than one home server answered. Paste the address of yours.";
    default:
      return "No relay chosen.";
  }
}

/** Whether the relay needs the person: only when security requires it (D270). */
export const relayNeedsYou = (r: RelayState | undefined) => !!r && ["needs-code", "needs-trusted-device", "relay-changed", "several"].includes(r.state);

/** A server app's state word, as SY-72's table says it. */
export function appStateWord(a: ServerApp): string {
  switch (a.state) {
    case "available":
      return "Update ready";
    case "up_to_date":
    case "updated":
      return "Up to date";
    case "updating":
      return "Updating";
    case "rolling_back":
      return "Rolling back";
    case "rolled_back":
      return "Rolled back";
    case "not_installed":
      return "Available";
    case "off":
      return "Off";
    case "failed":
      return "Failed";
    default:
      return "Not checked";
  }
}

/** The one update the Needs You block offers: the first app with a signed release ready. */
export const readyUpdate = (apps: ServerApp[]) => apps.find((a) => a.state === "available" && a.offered);

/** Bytes as `1.2 MB of 1 GB`. */
export function usageWords(u: { bytes: number; cap: number }): string {
  const f = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(b % 1e9 ? 1 : 0)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.round(b / 1e3)} KB`);
  return `${f(u.bytes)} of ${f(u.cap)}`;
}

/** The home server's row in the Devices list: shown once a home relay is linked. */
export function serverRow(r: RelayState, now = Date.now() / 1000): { name: string; reached: string; state: string; live: boolean } | null {
  if (r.kind !== "home" || r.state === "none") return null;
  const host = r.url ? r.url.replace(/^https?:\/\//, "").replace(/\/$/, "") : "your server";
  const live = r.state === "linked";
  return {
    name: `Home server · ${host}`,
    reached: r.verified_at ? ago(r.verified_at, now) : "—",
    state: live ? "Linked" : r.state === "unreachable" ? "Not reached" : "Needs you",
    live,
  };
}
