// Sample answers for sync, the relay and the home server (SY-71, SY-72, L5.19) in a plain browser:
// a home relay linked automatically, one Warpcore update ready, and one sign-in request waiting.
import type { TransportStatus } from "@/generated/TransportStatus";
import type { RelayState, ServerApp } from "@/places/devices/sync-words";

const T = Math.floor(Date.now() / 1000);
let bundlesOn = false;
let apps: ServerApp[] = [
  { app: "warpcore", name: "Warpcore", state: "available", version: "0.9.3", offered: "0.9.4", previous: "0.9.2", services: ["web", "api"], error: null, off: null, checked: T - 300 },
  { app: "synapse-relay", name: "Synapse relay · this container", state: "up_to_date", version: "1.4.2", offered: null, previous: null, services: ["relay"], error: null, off: null, checked: T - 300 },
  { app: "vale", name: "Vale gateway", state: "not_installed", version: null, offered: null, previous: null, services: [], error: null, off: null, checked: T - 300 },
];

const relay = (): RelayState => ({
  kind: "home", url: "https://relay.snds-server.com", workspace: "w-sample", linked_at: T - 2 * 86_400, state: "linked", verified_at: T - 120,
  about: {
    kind: "home", bundles: true,
    sees: ["Which devices talk, and when", "How much they send"],
    never_sees: ["Device keys, the fleet key and pairing secrets", "File contents and diffs", "Prompts and transcripts", "Approvals", "Recovery kits and persona credentials"],
  },
  usage: { bytes: 1_400_000, cap: 1_000_000_000, bundles_on: bundlesOn, devices: ["d-voyager", "d-workmbp", "d-windows", "p-0011223344556677"] },
  signin: [{ link: "https://relay.snds-server.com/signin#r.sample", via: "sso", who: "sean@example.com", name: "Pixel", at: T - 40 }],
  updates: { apps },
  synced_at: T - 20, down: [], error: null, hosted_url: null,
});

const transport = (): TransportStatus => ({
  device: "d-voyager", routes: ["relay"], relay: "home", head: 412,
  peers: [
    { device: "d-workmbp", route: "relay", sent_at: T - 30, heard: "relay", seen_at: T - 40, read_through: 210, acked: 412, gap: false },
    { device: "d-windows", route: "relay", sent_at: T - 30, heard: "relay", seen_at: T - 3 * 86_400, read_through: 88, acked: 300, gap: false },
  ],
});

export function syncSample(method: string, p: Record<string, unknown>): unknown {
  const app = String(p.app ?? "");
  const set = (f: (a: ServerApp) => ServerApp) => {
    apps = apps.map((a) => (a.app === app ? f(a) : a));
    return apps.find((a) => a.app === app);
  };
  switch (method) {
    case "relay_state":
      return relay();
    case "relay_choose":
      return { state: "linked" };
    case "relay_forget":
      return true;
    case "relay_bundles":
      bundlesOn = Boolean(p.on);
      return relay().usage;
    case "transport_status":
      return transport();
    case "server_check":
      return set((a) => ({ ...a, checked: T }));
    case "server_update":
      return set((a) => ({ ...a, state: "updated", previous: a.version, version: a.offered, offered: null }));
    case "server_rollback":
      return set((a) => ({ ...a, state: "rolled_back", offered: a.version, version: a.previous, previous: null }));
    default:
      return null;
  }
}
