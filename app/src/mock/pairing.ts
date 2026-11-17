// Sample answers for pairing (SY-73) in a plain browser: a code, then after a few seconds a phone
// answers with its words; Matches pairs it, Don't match declines. The device list (SY-70) and its
// removal (L5.18) answer from a sample roster.
import type { PairState } from "@/generated/PairState";

let made = 0;
const removed = new Set<string>();
const DAY = 86_400;
const T0 = Math.floor(Date.now() / 1000);
// The roster SY-70 draws: this Mac, the work laptop, the Windows PC and the phone.
const SAMPLE = [
  { device: "d-voyager", name: "Voyager-2", scope: "full", key: "d-voyager-7f3ac210", removed: false, this: true, added_at: null, added_by: null },
  { device: "d-workmbp", name: "Work MBP", scope: "full", key: "d-workmbp-9c41e07b", removed: false, this: false, added_at: T0 - DAY, added_by: "d-voyager" },
  { device: "d-windows", name: "Windows PC", scope: "full", key: "d-windows-31d0aa56", removed: false, this: false, added_at: T0 - 2 * DAY, added_by: "d-voyager" },
  { device: "p-0011223344556677", name: "iPhone", scope: "phone", key: "p-0011223344556677-5be2f019", removed: false, this: false, added_at: T0 - DAY, added_by: "d-voyager" },
];
let state: PairState | null = null;
const WORDS = ["amber", "tundra", "cobalt", "harbor"];

function now(): PairState | null {
  if (!state) return null;
  const s = Math.floor((Date.now() - made) / 1000);
  if (state.stage === "waiting" && s >= 4) state = { ...state, stage: "words", link: null, code: null, words: WORDS, joining: "iPhone", scope: "phone", seconds_left: 300 };
  if (state.stage === "waiting") state = { ...state, seconds_left: Math.max(0, 120 - s) };
  return state;
}

export function pairingSample(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "pair_start":
      made = Date.now();
      state = {
        id: "sample", stage: "waiting", link: "https://relay.example/pair#1.sample", code: "7KQM-4XPD", seconds_left: 120,
        words: null, joining: null, scope: null, device: null, refused: [],
      };
      return state;
    case "pair_state":
      return now();
    case "pair_confirm":
      state = { ...now()!, stage: p.matches ? "paired" : "declined", device: p.matches ? "p-0011223344556677" : null };
      return state;
    case "pair_cancel":
      state = null;
      return true;
    case "pair_undo":
      return { epoch: 2 };
    case "device_remove":
      removed.add(String(p.device));
      return { device: p.device, name: SAMPLE.find((d) => d.device === p.device)?.name ?? null, scope: "full", keys: [], epoch: 3, relay: { state: "revoked" }, fleet: "revouched" };
    default: {
      const t = Math.floor(Date.now() / 1000);
      return {
        devices: SAMPLE.filter((d) => !removed.has(d.device)),
        joins: [],
        peers: [
          { device: "d-workmbp", route: "direct", sent_at: t - 840, heard: "direct", seen_at: t - 840, read_through: 0, acked: 0, gap: false },
          { device: "d-windows", route: "relay", sent_at: t - 3 * 86_400, heard: "relay", seen_at: t - 3 * 86_400, read_through: 0, acked: 0, gap: false },
        ],
        relay_pending: [],
      };
    }
  }
}
