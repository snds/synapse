// Sample cases (browser build only): the states the ordinary sample never reaches, so a screen's
// loading, failed and empty forms can be seen, pictured and checked. A case is a name; while one
// is set, each answer the sample gives passes through four patch files in turn: this one (the
// foundation's), then lane-a.ts, lane-b.ts and lane-c.ts. A patch may replace an answer, hold it
// back for ever (a read that is still loading) or throw (a read that failed).
//
// `window.syDev.sample("<case>")` sets the case and starts every read again without a reload, so
// what the page already settled (the sample's questions, once answered) stays settled.
// `window.syDev.sample()` goes back to the ordinary sample. `window.syDev.calls()` lists the
// methods asked of the sample since the case was last set. The screenshot and accessibility
// tools set a screen's case before they look at it (scripts/headless.mjs, `sample` on an entry).
//
// This file's own cases, for any place:
//   loading             the workspace's reads never answer
//   failed              the workspace's reads fail
//   loading:<methods>   only the methods named, with commas between: `loading:overview,skills`
//   failed:<methods>    the same, failing
import type { QueryClient } from "@tanstack/react-query";

/**
 * One file's say over an answer. `answer` is what the sample (and the patches before this one)
 * gave, or `undefined` for a method the sample has no answer for; `sampleCase` is the case set, or
 * null. Return the answer to pass on: the same one, another, or `forever()`. Throw for a failed read.
 */
export type Patch = (method: string, params: Record<string, unknown>, answer: unknown, sampleCase: string | null) => unknown;

/** An answer that never comes: the read stays loading. */
export const forever = (): Promise<never> => new Promise<never>(() => {});

/** What a failed read says, in words like the service's. */
export const failure = (method: string): Error => new Error(`${method}: the sample service didn't answer (sample case)`);

/** The reads every place makes of the workspace: what "loading" and "failed" hold back with no methods named. */
export const WORKSPACE_READS = [
  "overview", "projects", "skills", "files", "harnesses", "history", "overrides", "proposals", "tools", "tool_jobs", "agent_fix_jobs", "imports",
];

/** A case's name as its state and the methods it names: `loading:overview,skills`. */
export function caseOf(name: string | null): { state: string; methods: string[] | null } | null {
  if (!name) return null;
  const at = name.indexOf(":");
  if (at < 0) return { state: name, methods: null };
  return { state: name.slice(0, at), methods: name.slice(at + 1).split(",").map((m) => m.trim()).filter(Boolean) };
}

/** The foundation's cases: loading and failed reads. */
export const patch: Patch = (method, _params, answer, sampleCase) => {
  const c = caseOf(sampleCase);
  if (!c || (c.state !== "loading" && c.state !== "failed")) return answer;
  if (!(c.methods ?? WORKSPACE_READS).includes(method)) return answer;
  if (c.state === "loading") return forever();
  throw failure(method);
};

let current: string | null = null;
let asked: string[] = [];

/** The case set, or null for the ordinary sample. */
export const sampleCase = (): string | null => current;

/** Notes a method asked of the sample, for `syDev.calls()`. */
export function noteCall(method: string): void {
  asked.push(method);
}

export type SyDev = {
  /** Sets the case (nothing, null or "" for the ordinary sample) and starts every read again. Returns the case now set. */
  sample: (name?: string | null) => string | null;
  /** The methods asked of the sample since `sample()` was last called, in order, repeats included. */
  calls: () => string[];
};

declare global {
  interface Window {
    syDev?: SyDev;
  }
}

/** Puts `syDev` on the window. In the app itself, where the service answers, it does nothing. */
export function installSyDev(queries: QueryClient): void {
  if (typeof window === "undefined" || "__TAURI_INTERNALS__" in window) return;
  window.syDev = {
    sample(name) {
      current = name || null;
      asked = [];
      // Every read starts again under the new case. Not awaited: a loading case never finishes.
      void queries.resetQueries();
      return current;
    },
    calls: () => [...asked],
  };
}
