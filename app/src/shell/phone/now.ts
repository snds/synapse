// The Now sheet's rows (the briefs' Y-02): everything that waits on you, one row each, calls
// first, then proposals, setup changes and runs held for a decision; and everything running.
// Plain functions over shared/needs-you.ts and shared/live.ts, so `npm test` runs them directly.
import type { Live } from "../../shared/live.ts";
import { waitingOnYou, type Waiting } from "../../shared/needs-you.ts";
import type { Go } from "../needs-you-words.ts";
import { liveWords, type StatusInput } from "../status.ts";

export type WaitingRow = {
  key: string;
  title: string;
  /** One line under the title: who it runs as, what kind of change, which project. */
  meta: string;
  /** For a call: the moment it is refused; the row shows the time left. */
  deadline?: number;
  /** The row's secondary button. */
  action: "Answer" | "Review" | "Decide";
  go: Go;
};

const projectName = (path: string) => path.split("/").filter(Boolean).slice(-2, -1)[0] ?? path;

/** One row per waiting thing, in the strip's priority; the same things `needsYou` counts. */
export function waitingRows(w: Waiting, service: (id: string) => string = (id) => id): WaitingRow[] {
  const rows: WaitingRow[] = [];
  for (const c of [...(w.calls ?? [])].sort((a, b) => a.deadline - b.deadline)) {
    rows.push({ key: `call:${c.n}`, title: `${c.tool} on ${service(c.service)}`, meta: `As ${c.identity}`, deadline: c.deadline, action: "Answer", go: { ask: true } });
  }
  const proposed = (c: { state?: string }) => c.state === undefined || c.state === "proposed";
  const harnessIds = new Set((w.harnessChanges ?? []).map((c) => c.id));
  for (const c of (w.proposals ?? []).filter((c) => proposed(c) && !harnessIds.has(c.id))) {
    rows.push({ key: `fix:${c.id}`, title: c.title, meta: "Fix", action: "Review", go: { to: "/health", search: { tab: "fixes", fix: c.id } } });
  }
  for (const c of (w.harnessChanges ?? []).filter(proposed)) {
    rows.push({ key: `harness:${c.id}`, title: c.title, meta: "Harness change", action: "Review", go: { to: "/harnesses", search: { tab: "review", proposal: c.id } } });
  }
  for (const r of (w.setup ?? []).filter((r) => r.state === "waiting").sort((a, b) => b.created - a.created)) {
    rows.push({ key: `setup:${r.id}`, title: r.installer, meta: "Setup change", action: "Review", go: { to: "/settings", search: { section: "workspace", details: "upkeep" } } });
  }
  const held = (w.runs ?? []).filter((r) => waitingOnYou(r).length > 0).sort((a, b) => Date.parse(b.at) - Date.parse(a.at));
  for (const r of held) {
    rows.push({ key: `run:${r.run}`, title: r.task, meta: r.project ? `Run // ${projectName(r.project)}` : "Run", action: "Decide", go: { to: "/harnesses", search: { run: r.run } } });
  }
  return rows;
}

export type RunningRow = {
  key: string;
  /** `Fixing // 12 of 55`. */
  title: string;
  progress?: { value: number; max: number };
  /** The run "Stop" can stop (`agent_fix_stop`); absent where the service can't stop it. */
  stop?: string;
};

/** One row per thing running, in the status line's order. */
export function runningRows(live: Live[], toolLabel?: StatusInput["toolLabel"]): RunningRow[] {
  return live.map((l, i) => {
    const w = liveWords(l, toolLabel);
    return { key: `${l.kind}:${"id" in l ? l.id : i}`, title: w.text, progress: w.progress, stop: w.stop };
  });
}
