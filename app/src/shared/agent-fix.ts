// What the shell and Settings need to know about fixing with an agent, without the fix's own
// screens: the cost limits a run uses, the run going now, and a finished run's own words. They
// lived in Remedies until 2026-11.
import { usePref } from "@/components/settings/store";
import { COST_LIMITS_KEY, DEFAULT_LIMITS, limitsOf, type CostLimits } from "@/lib/cost";
import type { AgentFixJob } from "@/lib/engine";
import { ANY_SCOPE } from "@/lib/prefs";

/** The run that's drafting now (or finishing the files it started, after Stop), if any. */
export const runningJob = (jobs?: AgentFixJob[]) => jobs?.find((j) => j.state === "running" || j.state === "stopping");

/** The cost limits a run uses: Settings' Agent costs, wherever they're set. */
export function useCostLimits() {
  const pref = usePref<CostLimits>(COST_LIMITS_KEY, DEFAULT_LIMITS, ANY_SCOPE);
  return { ...pref, limits: limitsOf(pref.value) };
}

/**
 * A finished run's own words (D192's Details): the engine's error, or each file the agent
 * couldn't fix and why. Null when the run has nothing more to say than its one line.
 */
export function fixRunWords(job: Pick<AgentFixJob, "error" | "results">): string | null {
  if (job.error) return job.error;
  const looks = job.results.filter((r) => r.state === "refused" || r.state === "failed");
  if (looks.length === 0) return null;
  return looks.map((r) => `${r.path}\n  ${r.state === "refused" ? "Not fixed" : "Failed"}: ${r.reason ?? "no reason given"}`).join("\n\n");
}
