// "Ask first" in the app (Stage 4 item 12, D199): the gateway's calls that wait for your answer.
// The shell asks the access process itself, as its `ui` role, and sends every change on
// `sy:approvals`; this file holds the view it sends, the words for it, the countdown, and the
// client over the shell's two commands. A person answers here; an agent's tools can't reach it.
import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { sampleApprovals } from "../mock/approvals.ts";

/** One call waiting for an answer, as the access process lists it. */
export type Waiting = {
  /** Its number, for the answer. */
  n: number;
  /** The service the gateway opened: `linear`, `github`, … */
  service: string;
  /** The identity it runs as, from your rules. */
  identity: string;
  tool: string;
  /** The call's arguments as the agent wrote them, unchecked, cut to 400 characters. */
  arguments: string;
  /** Seconds until it's refused. */
  refused_in: number;
};

/**
 * An identity a gateway couldn't use until you sign in again (no token, one that ran out and
 * couldn't renew, or one the vault can't open). The app offers Reconnect for it.
 */
export type SigninNeed = {
  identity: string;
  /** The service the gateway was opening: `linear`, `github`, … */
  service: string;
  /** The access process's own sentence. */
  reason: string;
  /** Unix seconds when it was first seen. */
  since: number;
};

/** Where the app stands with the access process. */
export type Reach = "ready" | "off" | "not_registered" | "blocked";

/** What the shell sends: where the app stands, and what's waiting. */
export type ApprovalsView = {
  reach: Reach;
  /** Why the app can't see the list, in the access process's words. */
  reason: string | null;
  /** How to fix it, in one sentence. */
  fix: string | null;
  version: number;
  waiting: Waiting[];
  /** Identities needing a sign-in; absent from an older shell. */
  signins?: SigninNeed[];
};

/** A waiting call with the moment it's refused, on this page's clock. */
export type Timed = Waiting & { deadline: number };

/** The shell's commands, and the events. */
export const APPROVAL_COMMANDS = { list: "approvals_list", answer: "approvals_answer" } as const;
export const APPROVALS_EVENT = "sy:approvals";
/** A click on the notification: open the list. */
export const APPROVALS_OPEN_EVENT = "sy:approvals-open";
/** A click on a sign-in notification: open the Reconnect dialog. */
export const RECONNECT_OPEN_EVENT = "sy:reconnect-open";

/** What the page can ask of the shell. */
export interface ApprovalsClient {
  list(): Promise<ApprovalsView>;
  /** Allow once (true) or deny (false). Resolves false when the call is no longer waiting. */
  answer(n: number, allow: boolean): Promise<boolean>;
  /** Every change; resolves to the unsubscribe. */
  onView(handler: (v: ApprovalsView) => void): Promise<() => void>;
  /** A click on the notification; resolves to the unsubscribe. */
  onOpen(handler: () => void): Promise<() => void>;
}

/** The client over the shell's commands and events. */
export function shellApprovals(call: typeof invoke = invoke, on: typeof listen = listen): ApprovalsClient {
  return {
    list: () => call<ApprovalsView>(APPROVAL_COMMANDS.list),
    answer: (n, allow) => call<boolean>(APPROVAL_COMMANDS.answer, { n, allow }),
    onView: (handler) => on<ApprovalsView>(APPROVALS_EVENT, (e) => handler(e.payload)),
    onOpen: (handler) => on(APPROVALS_OPEN_EVENT, () => handler()),
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** The page's one client: the shell's in the app, sample data in a plain browser. */
export const approvals: ApprovalsClient = IN_APP ? shellApprovals() : sampleApprovals();

/** The view the page holds, with each call's deadline. */
export type TimedView = Omit<ApprovalsView, "waiting"> & { waiting: Timed[] };

export const approvalsQuery = queryOptions({
  queryKey: ["approvals"],
  queryFn: async (): Promise<TimedView> => timed(await approvals.list(), undefined, Date.now()),
  staleTime: Infinity,
});

/**
 * Gives each call its deadline on this page's clock. A call already known keeps the deadline it
 * had, so the countdown doesn't jump when a later view arrives.
 */
export function timed(v: ApprovalsView, before: TimedView | undefined, now: number): TimedView {
  const known = new Map((before?.waiting ?? []).map((w) => [w.n, w.deadline]));
  return { ...v, waiting: v.waiting.map((w) => ({ ...w, deadline: known.get(w.n) ?? now + w.refused_in * 1000 })) };
}

/**
 * Keeps the view current from the shell's events. `onNew` hears of each call the page hadn't
 * seen. The page raises nothing for one: the needs-you block, or the phone's strip, shows it
 * (the briefs' Y-26: a call is not finished, so it gets no toast).
 */
export function followApprovals(queries: QueryClient, onNew: (w: Timed) => void = () => {}, client: ApprovalsClient = approvals): void {
  void client.onView((v) => {
    const before = queries.getQueryData<TimedView>(approvalsQuery.queryKey);
    const next = timed(v, before, Date.now());
    queries.setQueryData(approvalsQuery.queryKey, next);
    for (const w of fresh(before, next)) onNew(w);
  });
}

/** Asks for the layer to open: the needs-you block's Answer, the strip's, a click on the notification. */
const openers = new Set<() => void>();
export function openApprovals(): void {
  for (const o of openers) o();
}
/** Hears each request to open the list; returns the unsubscribe. */
export function onOpenApprovals(handler: () => void): () => void {
  openers.add(handler);
  return () => openers.delete(handler);
}

/**
 * Whether the Ask first layer is open. While it is, the layer itself shows the calls, so the
 * needs-you block and the phone's strip leave them out: one needs-you shape for one thing (Y-04).
 */
let layerOpen = false;
const layerListeners = new Set<() => void>();
export function setApprovalsLayerOpen(open: boolean): void {
  if (layerOpen === open) return;
  layerOpen = open;
  for (const l of layerListeners) l();
}
export const approvalsLayerOpen = (): boolean => layerOpen;
/** Hears each change of `approvalsLayerOpen`; returns the unsubscribe. */
export function onApprovalsLayerChange(listener: () => void): () => void {
  layerListeners.add(listener);
  return () => void layerListeners.delete(listener);
}

/** The calls in `next` that weren't in `before`. */
export function fresh(before: TimedView | undefined, next: TimedView): Timed[] {
  const seen = new Set((before?.waiting ?? []).map((w) => w.n));
  return next.waiting.filter((w) => !seen.has(w.n));
}

/** Whole seconds left before the call is refused. */
export function secondsLeft(deadline: number, now: number): number {
  return Math.max(0, Math.ceil((deadline - now) / 1000));
}

/**
 * A countdown as every app writes one (cross-app decisions 13): `MM:SS` with a leading zero
 * ("01:42"), and `NN S` under a minute ("45 S"). Unicron's `formatPromptCountdown` writes the same
 * from milliseconds; this one is here so the words can be tested without a browser.
 */
export function countdown(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  if (s < 60) return `${String(s).padStart(2, "0")} S`;
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

/** The time left, as a row shows it: "01:42", "45 S", "Timed out". */
export function timeLeft(deadline: number, now: number): string {
  const s = secondsLeft(deadline, now);
  return s === 0 ? TIMED_OUT : countdown(s);
}

/**
 * What a call that ran out reads, until the next update takes it off the list: Unicron's own word
 * (`agentPromptStateCopy.timedOut`), the same in all four apps (Synapse 18). A test holds the two equal.
 */
export const TIMED_OUT = "Timed out";

/** The same, read aloud: "1 minute 42 seconds left". */
export function timeLeftSpoken(deadline: number, now: number): string {
  const s = secondsLeft(deadline, now);
  if (s === 0) return TIMED_OUT;
  const m = Math.floor(s / 60);
  const parts = [m > 0 ? `${m} ${m === 1 ? "minute" : "minutes"}` : "", s % 60 > 0 ? `${s % 60} ${s % 60 === 1 ? "second" : "seconds"}` : ""];
  return `${parts.filter(Boolean).join(" ")} left`;
}

/**
 * The moments a waiting call is said aloud, in seconds left (Y-26; contract 5.1c C7): the timer on
 * screen is hidden from a screen reader, which hears the call when it arrives and at these three
 * points, never each second.
 */
export const SPOKEN_AT = [60, 30, 10] as const;

/**
 * The point a call just passed: `before` and `now` are the seconds left on two looks at the
 * clock, a second or so apart. Null between points, and once time is up. A look that skipped
 * several points (a tab that slept) says the latest one only.
 */
export function spokenPoint(before: number, now: number): (typeof SPOKEN_AT)[number] | null {
  if (now <= 0 || now >= before) return null;
  const passed = SPOKEN_AT.filter((p) => before > p && now <= p);
  return passed.length ? passed[passed.length - 1] : null;
}

/** What is said at a point: "30 seconds left to answer create_issue on Linear." */
export function spokenAt(point: (typeof SPOKEN_AT)[number], w: Pick<Waiting, "tool" | "service">): string {
  return `${point === 60 ? "1 minute" : `${point} seconds`} left to answer ${callSummary(w)}.`;
}

/** What is said when a call arrives: "An agent asks first: create_issue on Linear. 2 minutes to answer." */
export function spokenArrival(w: Pick<Waiting, "tool" | "service" | "refused_in">): string {
  const m = Math.floor(w.refused_in / 60);
  const time = w.refused_in >= 60 ? `${m} ${m === 1 ? "minute" : "minutes"}` : `${w.refused_in} seconds`;
  return `An agent asks first: ${callSummary(w)}. ${time} to answer.`;
}

/** Under 20 seconds: the countdown turns to a warning. */
export const URGENT_S = 20;

/** How many calls wait, for the layer's overline. */
export function waitingCount(v: Pick<ApprovalsView, "waiting"> | undefined): number {
  return v?.waiting.length ?? 0;
}

/** A known service's name; others as given. */
const SERVICES: Record<string, string> = { linear: "Linear", github: "GitHub", atlassian: "Atlassian" };
export function serviceName(s: string): string {
  return SERVICES[s] ?? s;
}

/** The one-line summary of a call: "create_issue on Linear". */
export function callSummary(w: Pick<Waiting, "tool" | "service">): string {
  return `${w.tool} on ${serviceName(w.service)}`;
}

/** The most of an agent's words the layer shows: what the access process itself cuts them to. */
export const ARGUMENTS_MAX = 400;

/** What the agent sent, for the layer: its words exactly (400 characters at most), or a sentence when it sent none. */
export function argumentsShown(w: Pick<Waiting, "arguments">): { text: string; empty: boolean } {
  return w.arguments.trim() === "" ? { text: "No arguments.", empty: true } : { text: w.arguments.slice(0, ARGUMENTS_MAX), empty: false };
}

/** The label over the arguments: they're the agent's, and nothing checked them. The overline role sets the capitals. */
export const ARGUMENTS_LABEL = "What the agent wrote · not checked";

/** The layer's one line under its title. */
export const ASK_FIRST_LINE = "Each answer covers one call. No answer in 2 minutes is a no.";

/** The toast after an answer: no full stop, the call named (cross-app decisions 12). */
export function answeredWords(allow: boolean, w: Pick<Waiting, "tool" | "service">): string {
  return `${allow ? "Allowed once" : "Denied"}: ${callSummary(w)}`;
}

/** What the sheet says when the app can't see the list, or null when it can. */
export function reachMessage(v: Pick<ApprovalsView, "reach" | "reason" | "fix"> | undefined): { title: string; body: string } | null {
  if (!v) return null;
  switch (v.reach) {
    case "ready":
      return null;
    case "off":
      return { title: "The access process isn't running", body: v.fix ?? "Start it with `sy-access serve`." };
    case "not_registered":
      return { title: "The app can't answer here yet", body: `The access process doesn't know this app. ${v.fix ?? ""}`.trim() };
    case "blocked":
      return { title: "The app can't reach the access process", body: v.fix ?? v.reason ?? "Something keeps the app from its socket." };
  }
}

/** What an answer that came too late says. */
export const TOO_LATE = "That call is no longer waiting.";

/** The plain words for a thrown error. */
export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : typeof e === "string" ? e : "That didn't work.";
}
