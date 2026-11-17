// The destructive-tool guard in the app (Stage L item L1.6, SY-05, LS2): an agent asks to retire
// or move items, and the person confirms or cancels here. The shell follows what's waiting in the
// service and sends every change on `sy:guard`; only the shell can answer, and its yes names the
// plan this window showed, so the service saves exactly that. No answer in 2 minutes is a no.
import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { countdown } from "./approvals.ts";
import { sampleGuard } from "../mock/guard.ts";

/** One ask waiting for the person, as the service lists it. */
export type GuardAsk = {
  /** Its number, for the answer. */
  n: number;
  /** The tool that asked: `propose_retire`. */
  tool: string;
  /** The agent app that asked, from its MCP handshake. */
  agent: string;
  /** The proposal's title: "Retire 2 items", "Move a.md to b.md". */
  title: string;
  /** Why, as the agent wrote it; nothing checked it. */
  why: string;
  /** The files that would go from where they are. */
  removes: string[];
  /** Where each one's text is kept, in the same order. */
  creates: string[];
  /** The hash of the exact plan; a yes names it. */
  plan: string;
  /** Seconds until it's a no. */
  refused_in: number;
};

/** What the shell sends. */
export type GuardView = {
  /** `ready`, or why the app can't answer: the service is off, or doesn't know this app. */
  reach: "ready" | "off" | "not_registered";
  reason: string | null;
  version: number;
  waiting: GuardAsk[];
};

export const GUARD_COMMANDS = { view: "guard_view", answer: "guard_answer" } as const;
export const GUARD_EVENT = "sy:guard";
export const GUARD_OPEN_EVENT = "sy:guard-open";

/** What the page can ask of the shell. */
export interface GuardClient {
  view(): Promise<GuardView | null>;
  /** Confirm (true) or cancel (false) ask `n`, for the plan shown. Resolves false when it's no longer waiting. */
  answer(n: number, yes: boolean, plan: string): Promise<boolean>;
  onView(handler: (v: GuardView) => void): Promise<() => void>;
}

export function shellGuard(call: typeof invoke = invoke, on: typeof listen = listen): GuardClient {
  return {
    view: () => call<GuardView | null>(GUARD_COMMANDS.view),
    answer: (n, yes, plan) => call<boolean>(GUARD_COMMANDS.answer, { n, yes, plan }),
    onView: (handler) => on<GuardView>(GUARD_EVENT, (e) => handler(e.payload)),
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** The page's one client: the shell's in the app, sample data in a plain browser. */
export const guard: GuardClient = IN_APP ? shellGuard() : sampleGuard();

/** An ask with the moment it's a no, on this page's clock. */
export type TimedAsk = GuardAsk & { deadline: number };
export type TimedGuardView = Omit<GuardView, "waiting"> & { waiting: TimedAsk[] };

const EMPTY: GuardView = { reach: "ready", reason: null, version: 0, waiting: [] };

export const guardQuery = queryOptions({
  queryKey: ["guard"],
  queryFn: async (): Promise<TimedGuardView> => timedAsks((await guard.view()) ?? EMPTY, undefined, Date.now()),
  staleTime: Infinity,
});

/** Gives each ask its deadline; an ask already known keeps its own, so the countdown doesn't jump. */
export function timedAsks(v: GuardView, before: TimedGuardView | undefined, now: number): TimedGuardView {
  const known = new Map((before?.waiting ?? []).map((w) => [w.n, w.deadline]));
  return { ...v, waiting: v.waiting.map((w) => ({ ...w, deadline: known.get(w.n) ?? now + w.refused_in * 1000 })) };
}

/** Keeps the view current from the shell's events. */
export function followGuard(queries: QueryClient, client: GuardClient = guard): void {
  void client.onView((v) => {
    const before = queries.getQueryData<TimedGuardView>(guardQuery.queryKey);
    queries.setQueryData(guardQuery.queryKey, timedAsks(v, before, Date.now()));
  });
}

/** The ask to show: the one that runs out first. */
export function currentAsk(v: Pick<TimedGuardView, "waiting"> | undefined): TimedAsk | undefined {
  return [...(v?.waiting ?? [])].sort((a, b) => a.deadline - b.deadline)[0];
}

const items = (n: number) => `${n} ${n === 1 ? "item" : "items"}`;

/** Whether the ask moves an item somewhere other than the archive. */
export function isMove(a: Pick<GuardAsk, "creates">): boolean {
  return a.creates.length > 0 && !a.creates.every((c) => c.startsWith("_archive/"));
}

/** The dialog's words for an ask (SY-05): the verb and the exact number, every time. */
export function askWords(a: Pick<GuardAsk, "removes" | "creates">): { overline: string; title: string; description: string; confirmLabel: string; keptAt: string } {
  const n = a.removes.length;
  if (isMove(a)) {
    return {
      overline: `Move // ${items(n)}`,
      title: n === 1 ? "Move this item?" : `Move these ${n} items?`,
      description: "Moved, not deleted. Nothing changes until you accept the proposal.",
      confirmLabel: `Move ${items(n)}`,
      keptAt: "Moves to",
    };
  }
  return {
    overline: `Archive // ${items(n)}`,
    title: n === 1 ? "Archive this item?" : `Archive these ${n} items?`,
    description: "Archived, not deleted. Nothing changes until you accept the proposal.",
    confirmLabel: `Archive ${items(n)}`,
    keptAt: "Kept at",
  };
}

/** Each file that goes, beside where its text is kept. */
export function askRows(a: Pick<GuardAsk, "removes" | "creates">): { item: string; kept: string }[] {
  return a.removes.map((item, i) => ({ item, kept: a.creates[i] ?? "" }));
}

/** The line over the dialog: who asks, and the time left. */
export function askNotice(a: Pick<GuardAsk, "agent">, deadline: number, now: number): string {
  const s = Math.max(0, Math.ceil((deadline - now) / 1000));
  return `${a.agent} asks // ${s === 0 ? "Timed out" : `${countdown(s)} left`}`;
}

/** The label over the agent's reason: its words, and nothing checked them. */
export const WHY_LABEL = "Why, as the agent wrote it // not checked";

/** The toast after an answer. */
export function guardAnsweredWords(yes: boolean, a: Pick<GuardAsk, "removes" | "creates">): string {
  const n = a.removes.length;
  if (!yes) return `Cancelled: nothing proposed`;
  return `${isMove(a) ? "Move" : "Archive"} of ${items(n)} sent to Proposals`;
}

/** What the dialog says when the app can't answer, or null when it can. */
export function guardReachMessage(v: Pick<GuardView, "reach" | "reason"> | undefined): string | null {
  if (!v || v.reach === "ready") return null;
  if (v.reach === "not_registered") return "This app can't confirm here yet. From your own terminal: sy-access register ui <this app>.";
  return v.reason ?? "The service isn't running.";
}
