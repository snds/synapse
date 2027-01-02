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
//
// Checks' cases (places/checks; the briefs' Y-07 and 4.0):
//   checks:none         nothing fails: the workspace was read and no issue is yours, or anyone's
//   checks:500-files    one check over 500 files: one row, and its detail pages the files
//   checks:left         one problem left for later, so the filter's "Left for later" holds a row
//   signin:out          Claude Code isn't signed in, so Connect on the welcome goes on to its sign-in
//   checks:stale        the workspace's first read answers and every later one fails, so a list
//                       is held when the read fails (`syDev.reread("overview")` reads it again)
//
// The review pattern's cases (shared/review; the briefs' Y-09):
//   review:changed      Approve is refused because a file changed since the draft; nothing is written
//   review:long         the harness change touches seven files, the first 130 lines long
//   fixes:applied       the sample's waiting fix was approved earlier: it is applied, with Undo
//   waits:none          nothing fails, and nothing waits on you: the Overview at rest
//   fixes:none          no fix waits or ever did (the harness change still waits under Harnesses)
//
// With or without a case, Approve, Reject and Undo change the sample's proposals for the page's
// life (until a case is set again), so what a press did shows: the state, the chip, the count.
import type { QueryClient } from "@tanstack/react-query";
import { openAdoptGate } from "../lib/adopt.ts";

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
  "overview", "projects", "skills", "files", "harnesses", "harness_catalog", "history", "overrides", "proposals", "tools", "tool_jobs", "agent_fix_jobs", "imports",
];

/** A case's name as its state and the methods it names: `loading:overview,skills`. */
export function caseOf(name: string | null): { state: string; methods: string[] | null } | null {
  if (!name) return null;
  const at = name.indexOf(":");
  if (at < 0) return { state: name, methods: null };
  return { state: name.slice(0, at), methods: name.slice(at + 1).split(",").map((m) => m.trim()).filter(Boolean) };
}

/** An issue as the sample's overview lists it. */
type SampleIssue = { check: string; severity: string; category: string; nodes: string[]; count: number; summary: string; fix: string; fix_kind: string };

/** One check over 500 files, in place of the sample's one-file issue of the same check. */
function fiveHundred(issues: SampleIssue[]): SampleIssue[] {
  const nodes = Array.from({ length: 500 }, (_, i) => `08-knowledge/reference/note-${String(i + 1).padStart(3, "0")}.md`);
  const big: SampleIssue = {
    check: "frontmatter.portable", severity: "medium", category: "frontmatter", nodes, count: nodes.length,
    summary: "Unquoted versions: YAML reads values like 0.2 as numbers.",
    fix: "Quote the value.", fix_kind: "mechanical",
  };
  return [...issues.filter((i) => i.check !== big.check), big];
}

/** Checks' cases (the briefs' Y-07): what the overview answers under each. */
function checksCase(method: string, answer: unknown, state: string): unknown {
  if (method !== "overview" || !answer || typeof answer !== "object") return answer;
  const overview = answer as { issues: SampleIssue[] };
  if (state === "checks:none") return { ...overview, issues: [] };
  if (state === "checks:500-files") return { ...overview, issues: fiveHundred(overview.issues) };
  if (state === "checks:left") return { ...overview, left: { "links.resolve:06-context/memory/decision-3.md": "2099-01-20" } };
  if (state === "checks:stale") {
    // The first read since the case was set answers; every later one fails, so a list is held.
    if (asked.filter((m) => m === "overview").length > 1) throw failure(method);
    return answer;
  }
  return answer;
}

/** A proposal as the sample answers it. */
type SampleProposal = { id: string; title: string; why: string; created: string; state: string; files: string[]; written: string[]; diff?: string };

/** What Approve, Reject and Undo did to the sample's proposals, by id, since the case was last set. */
let decided = new Map<string, string>();
const DECIDES: Record<string, string> = { apply: "applied", dismiss: "dismissed", undo: "undone" };

const isHarnessChange = (p: { files?: string[] }) => !!p.files?.length && p.files.every((f) => f.startsWith("harnesses/"));

/** A harness change's diff, in the harness file's own form (the ordinary sample has only a fix's diff). */
function harnessDiff(path: string): string {
  return [
    `--- a/${path}`, `+++ b/${path}`, "@@ -4,7 +4,7 @@",
    '   "criteria": [',
    '     { "id": "quotes", "level": "must",',
    '-      "statement": "Quotes from a source are 25 words or fewer." },',
    '+      "statement": "Quotes from a source are 40 words or fewer." },',
    '     { "id": "cited", "level": "must",',
    '       "statement": "Every claim names its source." },',
    "",
  ].join("\n");
}

/** Seven files, the first 130 lines long: past five a file list comes first, past 80 lines the rest wait. */
const LONG_FILES = ["harnesses/research.finding.json", "harnesses/research.finding/quotes.md", "harnesses/research.finding/sources.md", "harnesses/research.finding/README.md", "harnesses/research.finding/cases/long-quote.md", "harnesses/research.finding/cases/short-quote.md", "harnesses/research.finding/CHANGELOG.md"];
function longDiff(): string {
  const out: string[] = [];
  LONG_FILES.forEach((f, i) => {
    if (i === 0) {
      out.push(`--- a/${f}`, `+++ b/${f}`, "@@ -1,3 +1,131 @@", " {", '-  "version": 1,', '+  "version": 2,');
      for (let n = 1; n <= 129; n++) out.push(`+  "note-${String(n).padStart(3, "0")}": "a planted case the checker must catch",`);
      out.push(" }");
    } else if (i === 4) {
      out.push("--- /dev/null", `+++ b/${f}`, "@@ -0,0 +1,3 @@", "+# A quote of 38 words", "+", "+It passes at 40 and fails at 25.");
    } else {
      out.push(`--- a/${f}`, `+++ b/${f}`, "@@ -1,2 +1,2 @@", " # Research findings", "-Quotes stay under 25 words.", "+Quotes stay under 40 words.");
    }
  });
  return out.join("\n") + "\n";
}

/** The review pattern's cases, and what a press decided (see the head of this file). */
function reviewCase(method: string, params: Record<string, unknown>, answer: unknown, state: string | null): unknown {
  const id = typeof params.id === "string" ? params.id : "";
  if (method in DECIDES && id) {
    if (method === "apply" && state === "review:changed") throw new Error(`${id.includes("harness") ? "harnesses/research.finding.json" : "07-projects/18-generator/SPEC.md"} changed since the proposal was made; re-plan it`);
    decided.set(id, DECIDES[method]);
    return answer && typeof answer === "object" ? { ...answer, id, state: DECIDES[method] } : answer;
  }
  const decide = <T extends { id: string; state: string }>(p: T): T => {
    const was = state === "fixes:applied" && !isHarnessChange(p as { files?: string[] }) && p.state === "proposed" ? "applied" : p.state;
    return { ...p, state: decided.get(p.id) ?? was };
  };
  const long = <T extends SampleProposal>(p: T): T => (state === "review:long" && isHarnessChange(p) ? { ...p, files: LONG_FILES } : p);
  if (method === "proposals" && Array.isArray(answer)) {
    const list = (answer as SampleProposal[]).filter((p) => state !== "fixes:none" || isHarnessChange(p));
    return list.map((p) => long(decide(p)));
  }
  if (method === "proposal" && answer && typeof answer === "object") {
    const p = decide(answer as SampleProposal);
    if (!isHarnessChange(p)) return p;
    return long({ ...p, diff: state === "review:long" ? longDiff() : harnessDiff(p.files[0]) });
  }
  if (method === "harnesses" && answer && typeof answer === "object" && Array.isArray((answer as { proposals?: unknown }).proposals)) {
    const h = answer as { proposals: { id: string; state: string }[] };
    return { ...h, proposals: h.proposals.map((p) => ({ ...p, state: decided.get(p.id) ?? p.state })) };
  }
  return answer;
}

/** The foundation's cases: loading and failed reads, Checks' own, and the review pattern's. */
export const patch: Patch = (method, params, answer, sampleCase) => reviewCase(method, params, workspaceCase(method, params, answer, sampleCase), sampleCase);

const workspaceCase: Patch = (method, _params, answer, sampleCase) => {
  const c = caseOf(sampleCase);
  if (sampleCase === "signin:out" && method === "bridge_signin_apps" && Array.isArray(answer)) return answer.map((a) => (a.signed_in === true ? { ...a, accounts: [], signed_in: false } : a));
  if (sampleCase === "waits:none" && answer && typeof answer === "object") {
    if (method === "overview") return { ...answer, issues: [] };
    if (method === "proposals") return [];
    if (method === "setup") return { ...answer, requests: [] };
    if (method === "harnesses") return { ...answer, runs: [], proposals: [] };
    if (method === "coord_sessions") return { ...answer, paused: [] };
  }
  if (sampleCase?.startsWith("checks:")) return checksCase(method, answer, sampleCase);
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
  /** Reads one method's answer again, as when the service says it changed (`reread("overview")`). */
  reread: (method: string) => Promise<void>;
  /** Opens the adopt gate (SY-26, L2.4) for a source's item. */
  adopt: (source: string, item: string) => void;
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
      decided = new Map();
      // Every read starts again under the new case. Not awaited: a loading case never finishes.
      void queries.resetQueries();
      return current;
    },
    calls: () => [...asked],
    reread: (method) => queries.refetchQueries({ queryKey: [method] }),
    adopt: (source, item) => openAdoptGate({ source, item }),
  };
}
