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
};

/** A waiting call with the moment it's refused, on this page's clock. */
export type Timed = Waiting & { deadline: number };

/** The shell's commands, and the events. */
export const APPROVAL_COMMANDS = { list: "approvals_list", answer: "approvals_answer" } as const;
export const APPROVALS_EVENT = "sy:approvals";
/** A click on the notification: open the list. */
export const APPROVALS_OPEN_EVENT = "sy:approvals-open";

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

/** Keeps the view current from the shell's events. `onNew` hears of each call the page hadn't seen. */
export function followApprovals(queries: QueryClient, onNew: (w: Timed) => void, client: ApprovalsClient = approvals): void {
  void client.onView((v) => {
    const before = queries.getQueryData<TimedView>(approvalsQuery.queryKey);
    const next = timed(v, before, Date.now());
    queries.setQueryData(approvalsQuery.queryKey, next);
    for (const w of fresh(before, next)) onNew(w);
  });
}

/** Asks for the list to open: a toast's Review, the rail, a click on the notification. */
const openers = new Set<() => void>();
export function openApprovals(): void {
  for (const o of openers) o();
}
/** Hears each request to open the list; returns the unsubscribe. */
export function onOpenApprovals(handler: () => void): () => void {
  openers.add(handler);
  return () => openers.delete(handler);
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

/** The time left, as the sheet shows it: "1:42 left", "Out of time". */
export function timeLeft(deadline: number, now: number): string {
  const s = secondsLeft(deadline, now);
  if (s === 0) return "Out of time";
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")} left`;
}

/** The same, read aloud: "1 minute 42 seconds left". */
export function timeLeftSpoken(deadline: number, now: number): string {
  const s = secondsLeft(deadline, now);
  if (s === 0) return "Out of time";
  const m = Math.floor(s / 60);
  const parts = [m > 0 ? `${m} ${m === 1 ? "minute" : "minutes"}` : "", s % 60 > 0 ? `${s % 60} ${s % 60 === 1 ? "second" : "seconds"}` : ""];
  return `${parts.filter(Boolean).join(" ")} left`;
}

/** Under 20 seconds: the countdown turns to a warning. */
export const URGENT_S = 20;

/** How many calls wait, for the rail's count. */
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

/** What the agent sent, for the sheet: its words exactly, or a sentence when it sent none. */
export function argumentsShown(w: Pick<Waiting, "arguments">): { text: string; empty: boolean } {
  return w.arguments.trim() === "" ? { text: "The agent sent no arguments.", empty: true } : { text: w.arguments, empty: false };
}

/** The label over the arguments: they're the agent's, and nothing checked them. */
export const ARGUMENTS_LABEL = "The agent's words, not checked";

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

/** The toast's words when a call starts waiting. */
export function toastText(w: Pick<Waiting, "tool" | "service">): { title: string; description: string } {
  return { title: "An agent is waiting for your answer", description: `${callSummary(w)}. Review it to allow it once or deny it.` };
}

/** What an answer that came too late says. */
export const TOO_LATE = "That call isn't waiting any more. It was answered somewhere else, or ran out of time.";

/** The plain words for a thrown error. */
export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : typeof e === "string" ? e : "That didn't work.";
}
