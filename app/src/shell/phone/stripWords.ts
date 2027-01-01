// The phone's status strip in words (the briefs' Y-02; cross-app decisions 1 and 2): one strip on
// every screen, for the first thing that waits on you, else the first thing running, else (once
// the Overview or Checks has scrolled) how many checks fail. Plain functions over
// shared/needs-you.ts and shared/live.ts, so `npm test` runs them directly; Strip.tsx draws them.
import type { Live } from "../../shared/live.ts";
import type { NeedsYou } from "../../shared/needs-you.ts";
import type { Place } from "../nav.ts";
import { appName } from "../../places/coordination/words.ts";
import { ownAt, pauseGo, type Go } from "../needs-you-words.ts";
import type { Own } from "../../shared/needs-you.ts";
import { liveWords, count3, type StatusInput } from "../status.ts";

export type StripWords = {
  /** Yellow for what waits on you, the live colour for what runs, plain for a count. */
  tone: "needs-you" | "live" | "neutral";
  /** `Awaiting your review // 02`: the overline role sets the capitals. */
  meta: string;
  /** For an agent's call: the moment it is refused. The meta then carries the time left. */
  deadline?: number;
  /** How many things of another kind wait too: the meta ends `// +{n}`. */
  more?: number;
  title: string;
  /** The strip's one action; a needs-you strip always has one. */
  action?: { label: string; go: Go };
  /** A run's share done, for the segmented bar. */
  progress?: { value: number; max: number };
  /** What a screen reader hears, once, when the strip shows or changes. */
  announce: string;
  /** Shown only once the page has scrolled, in the bottom row (the drawn "Checks // 06 failing"). */
  scrolledOnly?: boolean;
};

export type StripInput = {
  needs: Pick<NeedsYou, "first" | "more">;
  live: Live[];
  /** A workspace being opened, by name. */
  opening?: string | null;
  place: Place;
  /** The checks that fail and are yours to deal with; absent until the workspace is read. */
  failing?: number;
  /** A service's name as a person reads it (`Linear`). */
  service?: (id: string) => string;
  toolLabel?: StatusInput["toolLabel"];
};

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);

/** What is running, in a few words under its counter. */
function liveTitle(l: Live, toolLabel?: StatusInput["toolLabel"]): string {
  switch (l.kind) {
    case "fix": return l.stopping ? "The agent finishes the files in hand" : `An agent is fixing ${l.of} ${plural(l.of, "file", "files")}`;
    case "scan": return l.name;
    case "tool": return `${toolLabel?.(l.tool, l.run) ?? l.tool} is running`;
    case "read": return "Reading the workspace";
  }
}

/**
 * The strip, or null when there is nothing to say. The priority (Y-02): an agent's call, then
 * proposals to review, setup changes and runs to decide, all in the needs-you tone with their
 * action; then what is running, with no action (a tap opens the Now sheet); then the count.
 */
export function stripWords(input: StripInput): StripWords | null {
  const { needs } = input;
  const service = input.service ?? ((id: string) => id);
  const more = needs.more || undefined;
  const first = needs.first;
  if (first) {
    switch (first.kind) {
      case "call": {
        const what = `${first.call.tool} on ${service(first.call.service)}`;
        return {
          tone: "needs-you", meta: "Agent asks", deadline: first.call.deadline, more, title: what,
          action: { label: "Answer", go: { ask: true } },
          announce: `An agent asks first: ${what}.`,
        };
      }
      case "pause": {
        const who = appName(first.pause.surface);
        const file = first.pause.path.split("/").pop() ?? first.pause.path;
        return {
          tone: "needs-you", meta: `Paused ${plural(first.count, "write", "writes")} · ${count3(first.count)}`, more, title: `${who} can't save ${file}`,
          action: { label: "Choose", go: pauseGo(first.pause) },
          announce: `${who} can't save ${file} until you choose.`,
        };
      }
      case "proposals":
        return {
          tone: "needs-you", meta: `Awaiting your review · ${count3(first.count)}`, more, title: first.first.title,
          action: {
            label: "Review",
            go: first.first.harness
              ? { to: "/harnesses", search: { tab: "review", proposal: first.first.id } }
              : { to: "/health", search: { tab: "fixes", fix: first.first.id } },
          },
          announce: `${first.count} ${plural(first.count, "change waits", "changes wait")} for your review.`,
        };
      case "setup":
        return {
          tone: "needs-you", meta: `Setup changes · ${count3(first.count)}`, more, title: "An agent asked for setup changes",
          action: { label: "Review", go: { to: "/settings", search: { section: "workspace", details: "upkeep" } } },
          announce: `An agent asked for ${first.count} setup ${plural(first.count, "change", "changes")}.`,
        };
      case "runs":
        return {
          tone: "needs-you", meta: `Runs to decide · ${count3(first.count)}`, more, title: first.run.task,
          action: { label: "Decide", go: { to: "/harnesses", search: { run: first.run.run } } },
          announce: `${first.count} ${plural(first.count, "run waits", "runs wait")} for your decision.`,
        };
    }
  }
  if (input.opening) return { tone: "live", meta: `Opening · ${input.opening}`, title: "Opening the workspace", announce: `Opening ${input.opening}.` };
  const running = input.live[0];
  if (running) {
    const w = liveWords(running, input.toolLabel);
    return { tone: "live", meta: w.text, title: liveTitle(running, input.toolLabel), progress: w.progress, announce: w.announce };
  }
  // A count, not an agent at work: the neutral tone, and only in the scrolled bottom row.
  if ((input.place === "home" || input.place === "health") && input.failing !== undefined) {
    const n = input.failing;
    return {
      tone: "neutral", meta: `Checks · ${count3(n)} failing`, title: n === 0 ? "Nothing needs a fix" : `${n} ${plural(n, "check needs", "checks need")} a fix`,
      announce: `${n} ${plural(n, "check fails", "checks fail")}.`, scrolledOnly: true,
    };
  }
  return null;
}

/** The meta line as text, the count of other kinds last: `Agent asks // 01:42 // +2`. */
export function stripMeta(w: Pick<StripWords, "meta" | "more">, time?: string): string {
  return [w.meta, time, w.more ? `+${w.more}` : undefined].filter(Boolean).join(" · ");
}

/**
 * What the strip leaves out on the screen it sits on (Synapse 16): what that place lists itself,
 * by the desktop block's own rule (ownAt), so Fixes never shows its own fix again in yellow; the
 * strip shows the next thing, or nothing. An agent's call always shows, unless the Ask first layer
 * that answers it is open.
 */
export function stripOwn(path: string, search: Record<string, unknown> = {}, asking = false): Own {
  const own: Own = { ...ownAt(path, search), calls: undefined };
  if (asking) own.calls = true;
  return own;
}
