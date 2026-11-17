// Sample answers for pairing (SY-73) in a plain browser: a code, then after a few seconds a phone
// answers with its words; Matches pairs it, Don't match declines.
import type { PairState } from "@/generated/PairState";

let made = 0;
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
    default:
      return { devices: [], joins: [] };
  }
}
