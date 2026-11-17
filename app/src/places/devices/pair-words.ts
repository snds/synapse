// SY-73's words and step, from a pairing's state. Plain functions, so `npm test` runs them.
import type { PairState } from "../../generated/PairState.ts";
import type { DeviceScope } from "../../generated/DeviceScope.ts";

/** Which of the three steps is on: 0 scan, 1 the words, 2 paired. */
export function stepOf(s: PairState | null): number {
  if (!s) return 0;
  if (s.stage === "paired") return 2;
  if (s.stage === "words") return 1;
  return 0;
}

/** What a device of this scope can do, as SY-73 says it. */
export const canWords = (scope: DeviceScope) => (scope === "phone" ? "See live sessions, approve or deny" : "Everything this Mac can");

/** What it can't. */
export const cantWords = (scope: DeviceScope) => (scope === "phone" ? "Read files, change the workspace, add devices" : "Nothing more than this Mac");

/** Seconds as `01:54`. */
export const mmss = (s: number) => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
