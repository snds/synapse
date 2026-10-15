import { queryOptions } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import type { IndexIssue } from "@/generated/IndexIssue";
import type { Overview } from "@/generated/Overview";
import { sampleOverview, type Proposal, type Severity } from "@/mock/data";

/**
 * The interface's one door to the engine (D81, D85). Inside the app, every read is a Tauri command
 * backed by the Rust crates. Opened in a plain browser (`npm run dev`), there's no engine, so the
 * same shapes come from sample data and the screen says so.
 */
export const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export type Source = "engine" | "sample";

/**
 * An issue as Health lists it: the engine's issue plus a stable id for the address bar. Agent
 * proposals (D84) arrive with agent jobs; until then only the sample data carries one.
 */
export type HealthIssue = IndexIssue & { id: string; severity: Severity; proposal?: Proposal };

export type OverviewData = Omit<Overview, "issues"> & { issues: HealthIssue[]; source: Source };

const SEVERITY_ORDER: Severity[] = ["critical", "high", "medium", "low", "info"];
const asSeverity = (s: string): Severity => (SEVERITY_ORDER as string[]).includes(s) ? (s as Severity) : "info";

function withIds(o: Overview & { issues: (IndexIssue & { proposal?: Proposal })[] }, source: Source): OverviewData {
  const issues = o.issues
    .map((i) => ({ ...i, severity: asSeverity(i.severity), id: `${i.check}:${i.path}` }))
    .sort((a, b) => SEVERITY_ORDER.indexOf(a.severity) - SEVERITY_ORDER.indexOf(b.severity) || a.path.localeCompare(b.path));
  return { ...o, issues, source };
}

export async function fetchOverview(): Promise<OverviewData> {
  if (!IN_APP) return withIds(sampleOverview, "sample");
  return withIds(await invoke<Overview>("overview"), "engine");
}

/** Refreshes the index at most every 30 s while the screen is in use; "Refresh" forces it. */
export const overviewQuery = queryOptions({ queryKey: ["overview"], queryFn: fetchOverview, staleTime: 30_000 });

export function severityCounts(issues: HealthIssue[]): Record<Severity, number> {
  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
  for (const i of issues) counts[i.severity] += 1;
  return counts;
}
