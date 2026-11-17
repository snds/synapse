// Sample answers for the recovery kit (SY-74) in a plain browser: a kit saved in Lockdown, with
// nothing printed yet. Printing or saving records the copy; a new kit clears them.
import type { KitStatus } from "@/generated/KitStatus";

const MADE = 1_763_164_800; // 2025-11-15
const WORDS = [
  "orbit", "lantern", "quiet", "fern", "glass", "harbor", "cedar", "maple", "comet", "violet", "sable", "tundra",
  "amber", "cobalt", "island", "falcon", "meadow", "pepper", "ripple", "summit", "velvet", "willow", "zephyr", "anchor",
];

let state: KitStatus = {
  made: true, at: MADE, fleet: "fleet-1a2b3c4d", here: true,
  copies: [{ place: "lockdown", at: MADE }], needs_copy: true,
};

const add = (place: KitStatus["copies"][number]["place"]) => {
  state = { ...state, copies: [...state.copies.filter((c) => c.place !== place), { place, at: Math.floor(Date.now() / 1000) }] };
  state = { ...state, needs_copy: !state.copies.some((c) => c.place === "paper" || c.place === "file") };
  return state;
};

export function recoverySample(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "recovery_state":
      return { ...state, restored: [] };
    case "recovery_make":
      state = { ...state, at: Math.floor(Date.now() / 1000), fleet: "fleet-5e6f7a8b", copies: [], needs_copy: true };
      return { fleet: state.fleet, retired: "fleet-1a2b3c4d", status: state };
    case "recovery_words":
      return { words: WORDS, link: "https://relay.example/restore#1.sample.d3M", relay: "https://relay.example", relay_workspace: "ws-0042", fleet: state.fleet };
    case "recovery_print":
      return { status: add("paper") };
    case "recovery_save":
      return { path: "~/Downloads/Recovery kit.html", status: add("file") };
    case "recovery_copy":
      return add(String(p.place) as KitStatus["copies"][number]["place"]);
    default:
      return null;
  }
}
