// The words at the end of the status line (the briefs' Y-01 and Y-04; cross-app decisions 1): at
// most two items, the live one first, then the place's own fact. Plain functions over what
// shared/live.ts already worked out, so `npm test` runs them directly; StatusLine.tsx draws them.
import type { Live } from "../shared/live.ts";
import type { Place } from "./nav.ts";

/** A count as mono text writes one: two digits (`07`), three from 100, a comma from 1,000 (cross-app decisions 13). */
export const two = (n: number): string => (n < 100 ? String(n).padStart(2, "0") : n.toLocaleString("en-US"));

export type StatusWords =
  | {
      kind: "live";
      /** `Fixing // 12 of 55`: the overline role sets the capitals. */
      text: string;
      /** The segmented bar: how much of the run is done. */
      progress?: { value: number; max: number };
      /** The run this item can stop (an agent's fixes, until it has been asked to stop). */
      stop?: string;
      /** What a screen reader is told, once: a sentence, not each tick. */
      announce: string;
    }
  | {
      kind: "fact";
      text: string;
      /** On the Overview and on Checks the fact carries the "Check again" action. */
      again: boolean;
    };

export type StatusInput = {
  /** A workspace being opened: the switcher's own pending state. */
  opening?: string | null;
  /** Everything running, the one to show first (shared/live.ts). */
  live: Live[];
  place: Place;
  /** When the workspace was last read, as the clock writes it (`15:37`). Absent before the first read. */
  checked?: string;
  /** A tool's name as a person reads it (`Doctor`), given its id and its run. */
  toolLabel?: (tool: string, run: string) => string | undefined;
};

/** One running thing, in the status line's words. */
export function liveWords(l: Live, toolLabel?: StatusInput["toolLabel"]): Extract<StatusWords, { kind: "live" }> {
  switch (l.kind) {
    case "fix":
      // Asked to stop, it finishes the files in hand and starts no more (D192): nothing left to stop.
      return l.stopping
        ? { kind: "live", text: `Stopping // ${two(l.left)} in hand`, progress: { value: l.done, max: Math.max(l.of, 1) }, announce: "The agent is stopping. It finishes the files in hand." }
        : { kind: "live", text: `Fixing // ${two(l.done)} of ${two(l.of)}`, progress: { value: l.done, max: Math.max(l.of, 1) }, stop: l.id, announce: `An agent is fixing ${l.of} ${l.of === 1 ? "file" : "files"}.` };
    case "scan":
      return { kind: "live", text: `Scanning // pass ${two(l.pass)} of ${two(l.of)}`, progress: { value: l.pass - 1, max: Math.max(l.of, 1) }, announce: `Scanning ${l.name}.` };
    case "tool": {
      const label = toolLabel?.(l.tool, l.run) ?? l.tool;
      return { kind: "live", text: `Running // ${label}`, announce: `Running ${label}.` };
    }
    case "read":
      return { kind: "live", text: l.workspace ? `Checking // ${l.workspace}` : "Checking", announce: l.workspace ? `Checking ${l.workspace}.` : "Checking the workspace." };
  }
}

/**
 * What the status line shows at its end, in order. A workspace being opened comes before anything
 * else running, since the person just asked for it; then the first running thing. The place's
 * fact (`Checked // 15:37`) follows, except while the workspace is being read: the read's item
 * becomes the fact when it ends (Y-04).
 */
export function statusWords(input: StatusInput): StatusWords[] {
  const out: StatusWords[] = [];
  if (input.opening) out.push({ kind: "live", text: `Opening // ${input.opening}`, announce: `Opening ${input.opening}.` });
  else if (input.live.length > 0) out.push(liveWords(input.live[0], input.toolLabel));
  const reading = input.live.some((l) => l.kind === "read");
  if (input.checked && !reading) out.push({ kind: "fact", text: `Checked // ${input.checked}`, again: input.place === "home" || input.place === "health" });
  return out;
}
