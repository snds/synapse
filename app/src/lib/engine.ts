import { type QueryClient, queryOptions } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Issue } from "@/generated/Issue";
import type { Overview } from "@/generated/Overview";
import type { Severity } from "@/generated/Severity";
import { sampleOverview, type Proposal } from "@/mock/data";

/**
 * The interface's one door to the engine (D81, D85). Inside the app, every read is a Tauri command
 * backed by the Rust crates. Opened in a plain browser (`npm run dev`), there's no engine, so the
 * same shapes come from sample data and the screen says so.
 */
export const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export type Source = "engine" | "sample";

/**
 * An issue as Health lists it: what the checks found, plus a stable id for the address bar.
 * Agent proposals (D84) arrive with agent jobs; until then only the sample data carries one.
 */
export type HealthIssue = Issue & { id: string; proposal?: Proposal };

export type OverviewData = Omit<Overview, "issues"> & { issues: HealthIssue[]; source: Source };

/** The checks already sort issues, most severe first. This adds ids: check and first file, numbered when they repeat. */
function withIds(o: Overview & { issues: (Issue & { proposal?: Proposal })[] }, source: Source): OverviewData {
  const seen = new Map<string, number>();
  const issues = o.issues.map((i) => {
    const base = `${i.check}:${i.nodes[0] ?? ""}`;
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return { ...i, id: n ? `${base}:${n}` : base };
  });
  return { ...o, issues, source };
}

export async function fetchOverview(): Promise<OverviewData> {
  if (!IN_APP) return withIds(sampleOverview, "sample");
  return withIds(await invoke<Overview>("overview"), "engine");
}

/**
 * The service keeps the index current and pushes what changed (D91, D96), so the screens refresh on
 * its events. The 30 s staleness is only a fallback.
 */
export const overviewQuery = queryOptions({ queryKey: ["overview"], queryFn: fetchOverview, staleTime: 30_000 });

/** Refreshes the screens when the service reports a change or a new status. Inside the app only. */
export function followEngine(queries: QueryClient): void {
  if (!IN_APP) return;
  void listen<{ kind: string }>("sy:event", (e) => {
    if (e.payload.kind === "change" || e.payload.kind === "status") {
      void queries.invalidateQueries({ queryKey: ["overview"] });
    }
  });
}

export function severityCounts(issues: HealthIssue[]): Record<Severity, number> {
  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
  for (const i of issues) counts[i.severity] += 1;
  return counts;
}

/** Where an issue is: one file, or the first of several. */
export function issuePlace(i: Issue): string {
  const first = i.nodes[0] ?? "";
  return i.count > 1 ? `${first} and ${(i.count - 1).toLocaleString()} more` : first;
}
